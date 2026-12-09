//! The UxAS configuration manager (`UxAS.Common.Configuration_Manager`).
//!
//! The manager loads the *base* XML configuration of a UxAS entity and, from
//! it, resolves the bridges and services to enable at start-up.
//!
//! # Configuration schema
//!
//! ```xml
//! <UxAS FormatVersion="1.0" EntityID="100" EntityType="Aircraft">
//!     <Bridge Type="LmcpObjectNetworkPublishPullBridge"
//!             AddressPUB="tcp://127.0.0.1:5560" AddressPULL="tcp://127.0.0.1:5561">
//!         <SubscribeToMessage MessageType="afrl.cmasi.MissionCommand"/>
//!     </Bridge>
//!     <Service Type="AutomationRequestValidatorService"/>
//! </UxAS>
//! ```
//!
//! * The first element named `UxAS` (anywhere in the document, in document
//!   order) carries the entity information: `EntityID` (a non-empty unsigned
//!   32-bit integer) and `EntityType` (a non-empty string of at most
//!   [`ENTITY_TYPE_MAX_LENGTH`] bytes). Loading fails if either is missing.
//!   The other attributes (`ConsoleLoggerSeverityLevel`, ...) are not
//!   interpreted yet, as in the Ada original.
//! * [`ConfigurationManager::enabled_services`] and
//!   [`ConfigurationManager::enabled_bridges`] return a new `UxAS` element
//!   with `FormatVersion="1.0"`, the `EntityID` and `EntityType` of the
//!   loaded configuration, and as children deep copies of *all* elements
//!   named `Service` (respectively `Bridge`), found anywhere in the base
//!   document, in document order.
//!
//! # Differences from the Ada version
//!
//! * Errors are reported with [`ConfigError`] instead of a `Boolean` result.
//!   In particular a malformed `EntityID` is an error rather than an
//!   unhandled `Constraint_Error`, and a failure to parse the XML is always an
//!   error (the Ada code leaves its `Result` unset in that case).
//! * `EntityID` accepts decimal digits with an optional `+` sign and
//!   surrounding white space, not the other Ada literal forms (underscores,
//!   based literals).
//! * [`ConfigurationManager::component_data_directory`] implements the
//!   behaviour documented by the C++ original (no second `/` is added when the
//!   name already ends in `/`). The Ada code compares the index of the last
//!   `/` with 1 instead, which only omits the separator for names such as
//!   `"/"` or `"/x"`.
//! * The enabled services and bridges are an owned [`XmlElement`] tree rather
//!   than an XMLAda DOM node. Comments and text nodes are not retained.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use thiserror::Error;

use crate::string_constant::{BRIDGE, ENTITY_ID, ENTITY_TYPE, SERVICE, UXAS};

/// Maximum length in bytes of the entity type (`Entity_Type_Max_Length`).
pub const ENTITY_TYPE_MAX_LENGTH: usize = 255;

/// Maximum length in bytes of the root data work directory
/// (`Root_Work_Dir_Capacity`).
pub const ROOT_WORK_DIR_CAPACITY: usize = 255;

/// True if using ZeroMQ multi-part messaging; false for single-part messaging.
pub const IS_ZEROMQ_MULTIPART_MESSAGE: bool = false;

/// Application root data directory, which hosts the input data of components.
pub const ROOT_DATAIN_DIRECTORY: &str = "./datain/";

/// Application root reference data directory.
pub const ROOT_DATAREF_DIRECTORY: &str = "./dataref/";

/// Initial value of the application root work directory, which hosts the
/// in-work and output files of components.
pub const DEFAULT_ROOT_DATA_WORK_DIRECTORY: &str = "./datawork/";

const FORMAT_VERSION: &str = "FormatVersion";
const FORMAT_VERSION_VALUE: &str = "1.0";

/// Errors reported by the [`ConfigurationManager`].
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The XML file could not be read.
    #[error("could not read XML file '{0}': {1}")]
    Io(String, #[source] std::io::Error),
    /// The XML is not well formed.
    #[error("could not parse XML: {0}")]
    Parse(#[from] roxmltree::Error),
    /// The document has no `UxAS` element.
    #[error("no UxAS element found in the XML configuration")]
    MissingUxasElement,
    /// The `UxAS` element has no (or an empty) `EntityID` attribute.
    #[error("the UxAS element has no EntityID attribute")]
    MissingEntityId,
    /// The `EntityID` attribute is not an unsigned 32-bit integer.
    #[error("invalid EntityID '{0}'")]
    InvalidEntityId(String),
    /// The `UxAS` element has no (or an empty) `EntityType` attribute.
    #[error("the UxAS element has no EntityType attribute")]
    MissingEntityType,
    /// The `EntityType` is longer than [`ENTITY_TYPE_MAX_LENGTH`].
    #[error(
        "EntityType is {0} bytes long, the maximum is {max}",
        max = ENTITY_TYPE_MAX_LENGTH
    )]
    EntityTypeTooLong(usize),
    /// No base XML configuration is loaded.
    #[error("no base XML configuration is loaded")]
    NotLoaded,
    /// The root data work directory is longer than [`ROOT_WORK_DIR_CAPACITY`].
    #[error(
        "root data work directory is {0} bytes long, the maximum is {max}",
        max = ROOT_WORK_DIR_CAPACITY
    )]
    RootDataWorkDirectoryTooLong(usize),
}

/// An owned XML element: name, attributes in document order and child
/// elements in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    /// The element (tag) name.
    pub name: String,
    /// The attributes as `(name, value)` pairs in document order.
    pub attributes: Vec<(String, String)>,
    /// The child elements in document order.
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    fn from_node(xml_node: roxmltree::Node<'_, '_>) -> Self {
        let attributes = xml_node
            .attributes()
            .map(|attr| (attr.name().to_owned(), attr.value().to_owned()))
            .collect();
        let children = xml_node
            .children()
            .filter(|child| child.is_element())
            .map(Self::from_node)
            .collect();
        Self {
            name: xml_node.tag_name().name().to_owned(),
            attributes,
            children,
        }
    }

    /// The value of the attribute `name`, if present.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let found = self.attributes.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    /// The value of the attribute `name`, or the empty string if absent (the
    /// behaviour of the DOM `Get_Attribute`).
    pub fn attribute_or_empty(&self, name: &str) -> &str {
        self.attribute(name).unwrap_or("")
    }

    /// This element and all its descendants named `name`, in document order.
    pub fn elements_named(&self, name: &str) -> Vec<&XmlElement> {
        let mut found = Vec::new();
        self.collect_named(name, &mut found);
        found
    }

    /// The first element named `name` among this element and its descendants.
    pub fn first_named(&self, name: &str) -> Option<&XmlElement> {
        self.elements_named(name).into_iter().next()
    }

    fn collect_named<'a>(&'a self, name: &str, found: &mut Vec<&'a XmlElement>) {
        if self.name == name {
            found.push(self);
        }
        for child in &self.children {
            child.collect_named(name, found);
        }
    }
}

fn parse_entity_id(text: &str) -> Result<u32, ConfigError> {
    let Ok(id) = text.trim().parse::<u32>() else {
        return Err(ConfigError::InvalidEntityId(text.to_owned()));
    };
    Ok(id)
}

/// Loads the base XML configuration and resolves the enabled bridges and
/// services from it.
#[derive(Debug, Clone)]
pub struct ConfigurationManager {
    entity_id: u32,
    entity_type: String,
    base: Option<XmlElement>,
    root_data_work_dir: String,
}

impl Default for ConfigurationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigurationManager {
    /// Create a manager with no configuration loaded, entity ID 0 and an empty
    /// entity type.
    pub fn new() -> Self {
        Self {
            entity_id: 0,
            entity_type: String::new(),
            base: None,
            root_data_work_dir: DEFAULT_ROOT_DATA_WORK_DIRECTORY.to_owned(),
        }
    }

    /// The process wide manager (`Instance`), created on first use.
    pub fn instance() -> &'static Mutex<ConfigurationManager> {
        static INSTANCE: OnceLock<Mutex<ConfigurationManager>> = OnceLock::new();
        INSTANCE.get_or_init(|| Mutex::new(ConfigurationManager::new()))
    }

    /// Load the base configuration from the XML file at `xml_file_path`
    /// (`Load_Base_XML_File`). Any previously loaded configuration is
    /// unloaded first, even if loading fails.
    pub fn load_base_xml_file(&mut self, xml_file_path: &Path) -> Result<(), ConfigError> {
        self.base = None;
        let text = match std::fs::read_to_string(xml_file_path) {
            Ok(text) => text,
            Err(source) => {
                let path = xml_file_path.display().to_string();
                return Err(ConfigError::Io(path, source));
            }
        };
        self.load_xml(&text)
    }

    /// Load the base configuration from `xml_content` (`Load_Base_XML_String`).
    /// Any previously loaded configuration is unloaded first, even if loading
    /// fails.
    pub fn load_base_xml_string(&mut self, xml_content: &str) -> Result<(), ConfigError> {
        self.base = None;
        self.load_xml(xml_content)
    }

    /// Unload the base configuration (`Unload_XML`). The entity ID and type
    /// keep their last values.
    pub fn unload_xml(&mut self) {
        self.base = None;
    }

    /// True if a base configuration is loaded.
    pub fn is_loaded(&self) -> bool {
        self.base.is_some()
    }

    /// The entity ID of the last configuration loaded (0 if none).
    pub fn entity_id(&self) -> u32 {
        self.entity_id
    }

    /// The entity type of the last configuration loaded (empty if none).
    pub fn entity_type(&self) -> &str {
        &self.entity_type
    }

    /// The application root work directory.
    pub fn root_data_work_directory(&self) -> &str {
        &self.root_data_work_dir
    }

    /// Replace the application root work directory.
    ///
    /// Fails if `value` is longer than [`ROOT_WORK_DIR_CAPACITY`] bytes.
    pub fn set_root_data_work_directory(&mut self, value: &str) -> Result<(), ConfigError> {
        if value.len() > ROOT_WORK_DIR_CAPACITY {
            return Err(ConfigError::RootDataWorkDirectoryTooLong(value.len()));
        }
        self.root_data_work_dir = value.to_owned();
        Ok(())
    }

    /// The data directory of a component: [`ROOT_DATAIN_DIRECTORY`], the name
    /// stripped of surrounding spaces and a trailing `/` if the name does not
    /// already end in one (`Component_Data_Directory`).
    pub fn component_data_directory(directory_name: &str) -> String {
        let trimmed = directory_name.trim_matches(' ');
        let suffix = if trimmed.ends_with('/') { "" } else { "/" };
        format!("{ROOT_DATAIN_DIRECTORY}{trimmed}{suffix}")
    }

    /// The configuration of the services to enable at start-up
    /// (`Get_Enabled_Services`): see the [module documentation](self).
    pub fn enabled_services(&self) -> Result<XmlElement, ConfigError> {
        self.enabled_components(SERVICE)
    }

    /// The configuration of the bridges to enable at start-up
    /// (`Get_Enabled_Bridges`): see the [module documentation](self).
    pub fn enabled_bridges(&self) -> Result<XmlElement, ConfigError> {
        self.enabled_components(BRIDGE)
    }

    fn enabled_components(&self, node_name: &str) -> Result<XmlElement, ConfigError> {
        let base = self.base.as_ref().ok_or(ConfigError::NotLoaded)?;
        let attributes = vec![
            (FORMAT_VERSION.to_owned(), FORMAT_VERSION_VALUE.to_owned()),
            (ENTITY_ID.to_owned(), self.entity_id.to_string()),
            (ENTITY_TYPE.to_owned(), self.entity_type.clone()),
        ];
        let matching = base.elements_named(node_name);
        let children: Vec<XmlElement> = matching.into_iter().cloned().collect();
        Ok(XmlElement {
            name: UXAS.to_owned(),
            attributes,
            children,
        })
    }

    fn load_xml(&mut self, xml_text: &str) -> Result<(), ConfigError> {
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        };
        let text = xml_text.trim_start_matches('\u{feff}');
        let document = roxmltree::Document::parse_with_options(text, options)?;
        let root = XmlElement::from_node(document.root_element());
        self.set_entity_values_from_xml_node(&root)?;
        self.base = Some(root);
        Ok(())
    }

    fn set_entity_values_from_xml_node(&mut self, root: &XmlElement) -> Result<(), ConfigError> {
        let found = root.first_named(UXAS);
        let uxas = found.ok_or(ConfigError::MissingUxasElement)?;

        let id_text = uxas.attribute_or_empty(ENTITY_ID);
        if id_text.is_empty() {
            return Err(ConfigError::MissingEntityId);
        }
        self.entity_id = parse_entity_id(id_text)?;

        let type_text = uxas.attribute_or_empty(ENTITY_TYPE);
        if type_text.is_empty() {
            return Err(ConfigError::MissingEntityType);
        }
        if type_text.len() > ENTITY_TYPE_MAX_LENGTH {
            return Err(ConfigError::EntityTypeTooLong(type_text.len()));
        }
        self.entity_type = type_text.to_owned();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes" ?>
<UxAS FormatVersion="1.0" EntityID="42" EntityType="Aircraft">
    <!-- a comment -->
    <Bridge Type="LmcpObjectNetworkTcpBridge" TcpAddress="tcp://127.0.0.1:5555">
        <SubscribeToMessage MessageType="a"/>
    </Bridge>
    <Service Type="First" Key="1 &amp; 2"/>
    <Service Type="Second"/>
</UxAS>"#;

    fn loaded() -> ConfigurationManager {
        let mut manager = ConfigurationManager::new();
        manager.load_base_xml_string(SAMPLE).unwrap();
        manager
    }

    #[test]
    fn defaults() {
        let manager = ConfigurationManager::new();
        assert!(!manager.is_loaded());
        assert_eq!(manager.entity_id(), 0);
        assert_eq!(manager.entity_type(), "");
        assert_eq!(manager.root_data_work_directory(), "./datawork/");
    }

    #[test]
    fn loads_entity_values() {
        let manager = loaded();
        assert!(manager.is_loaded());
        assert_eq!(manager.entity_id(), 42);
        assert_eq!(manager.entity_type(), "Aircraft");
    }

    #[test]
    fn enabled_services_in_document_order() {
        let services = loaded().enabled_services().unwrap();
        assert_eq!(services.name, "UxAS");
        assert_eq!(services.attribute("FormatVersion"), Some("1.0"));
        assert_eq!(services.attribute("EntityID"), Some("42"));
        assert_eq!(services.attribute("EntityType"), Some("Aircraft"));
        let children = &services.children;
        let types: Vec<&str> = children
            .iter()
            .map(|service| service.attribute_or_empty("Type"))
            .collect();
        assert_eq!(types, ["First", "Second"]);
        assert_eq!(services.children[0].attribute("Key"), Some("1 & 2"));
        assert_eq!(services.children[1].attribute("Key"), None);
    }

    #[test]
    fn enabled_bridges_are_deep_copies() {
        let bridges = loaded().enabled_bridges().unwrap();
        assert_eq!(bridges.children.len(), 1);
        let bridge = &bridges.children[0];
        assert_eq!(bridge.name, "Bridge");
        let address = bridge.attribute("TcpAddress");
        assert_eq!(address, Some("tcp://127.0.0.1:5555"));
        assert_eq!(bridge.children.len(), 1);
        assert_eq!(bridge.children[0].name, "SubscribeToMessage");
    }

    #[test]
    fn nested_services_are_found_too() {
        let xml = r#"<UxAS EntityID="1" EntityType="t">
            <Service Type="a"><Service Type="b"/></Service>
        </UxAS>"#;
        let mut manager = ConfigurationManager::new();
        manager.load_base_xml_string(xml).unwrap();
        let services = manager.enabled_services().unwrap();
        assert_eq!(services.children.len(), 2);
        assert_eq!(services.children[0].children.len(), 1);
        assert_eq!(services.children[1].attribute("Type"), Some("b"));
    }

    #[test]
    fn uxas_element_may_be_nested() {
        let xml = r#"<Wrapper><UxAS EntityID="7" EntityType="Ship"/></Wrapper>"#;
        let mut manager = ConfigurationManager::new();
        manager.load_base_xml_string(xml).unwrap();
        assert_eq!(manager.entity_id(), 7);
        assert!(manager.enabled_services().unwrap().children.is_empty());
    }

    #[test]
    fn enabled_components_require_a_loaded_configuration() {
        let manager = ConfigurationManager::new();
        let services = manager.enabled_services();
        assert!(matches!(services, Err(ConfigError::NotLoaded)));
        let bridges = manager.enabled_bridges();
        assert!(matches!(bridges, Err(ConfigError::NotLoaded)));
    }

    #[test]
    fn unload_clears_the_configuration() {
        let mut manager = loaded();
        manager.unload_xml();
        assert!(!manager.is_loaded());
        assert!(manager.enabled_services().is_err());
        assert_eq!(manager.entity_id(), 42);
    }

    #[test]
    fn reload_replaces_and_failed_reload_unloads() {
        let mut manager = loaded();
        let xml = r#"<UxAS EntityID="9" EntityType="Other"/>"#;
        manager.load_base_xml_string(xml).unwrap();
        assert_eq!(manager.entity_id(), 9);
        assert!(manager.enabled_services().unwrap().children.is_empty());
        assert!(manager.load_base_xml_string("<UxAS").is_err());
        assert!(!manager.is_loaded());
    }

    #[test]
    fn malformed_xml_is_a_parse_error() {
        let mut manager = ConfigurationManager::new();
        let result = manager.load_base_xml_string("<UxAS EntityID=");
        assert!(matches!(result, Err(ConfigError::Parse(_))));
    }

    #[test]
    fn missing_uxas_element() {
        let mut manager = ConfigurationManager::new();
        let result = manager.load_base_xml_string("<Other/>");
        assert!(matches!(result, Err(ConfigError::MissingUxasElement)));
        assert!(!manager.is_loaded());
    }

    #[test]
    fn missing_or_empty_entity_id() {
        let mut manager = ConfigurationManager::new();
        let result = manager.load_base_xml_string(r#"<UxAS EntityType="t"/>"#);
        assert!(matches!(result, Err(ConfigError::MissingEntityId)));
        let result = manager.load_base_xml_string(r#"<UxAS EntityID="" EntityType="t"/>"#);
        assert!(matches!(result, Err(ConfigError::MissingEntityId)));
    }

    #[test]
    fn invalid_entity_id() {
        let mut manager = ConfigurationManager::new();
        for bad in ["abc", "-1", "4294967296", "1.5"] {
            let xml = format!(r#"<UxAS EntityID="{bad}" EntityType="t"/>"#);
            let result = manager.load_base_xml_string(&xml);
            let is_invalid = matches!(result, Err(ConfigError::InvalidEntityId(_)));
            assert!(is_invalid, "{bad}");
        }
        let xml = r#"<UxAS EntityID="4294967295" EntityType="t"/>"#;
        manager.load_base_xml_string(xml).unwrap();
        assert_eq!(manager.entity_id(), u32::MAX);
    }

    #[test]
    fn missing_entity_type_unloads_but_keeps_entity_id() {
        let mut manager = ConfigurationManager::new();
        let result = manager.load_base_xml_string(r#"<UxAS EntityID="5"/>"#);
        assert!(matches!(result, Err(ConfigError::MissingEntityType)));
        assert!(!manager.is_loaded());
        assert_eq!(manager.entity_id(), 5);
    }

    #[test]
    fn entity_type_length_limit() {
        let mut manager = ConfigurationManager::new();
        let longest = "x".repeat(ENTITY_TYPE_MAX_LENGTH);
        let xml = format!(r#"<UxAS EntityID="1" EntityType="{longest}"/>"#);
        manager.load_base_xml_string(&xml).unwrap();
        let too_long = "x".repeat(ENTITY_TYPE_MAX_LENGTH + 1);
        let xml = format!(r#"<UxAS EntityID="1" EntityType="{too_long}"/>"#);
        let result = manager.load_base_xml_string(&xml);
        assert!(matches!(result, Err(ConfigError::EntityTypeTooLong(256))));
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let mut manager = ConfigurationManager::new();
        let result = manager.load_base_xml_file(Path::new("./does-not-exist-cfg.xml"));
        assert!(matches!(result, Err(ConfigError::Io(_, _))));
    }

    #[test]
    fn component_data_directory() {
        let dir = ConfigurationManager::component_data_directory;
        assert_eq!(dir("Component"), "./datain/Component/");
        assert_eq!(dir("  Component  "), "./datain/Component/");
        assert_eq!(dir("Component/"), "./datain/Component/");
        assert_eq!(dir("a/b"), "./datain/a/b/");
        assert_eq!(dir(""), "./datain//");
    }

    #[test]
    fn root_data_work_directory_capacity() {
        let mut manager = ConfigurationManager::new();
        manager.set_root_data_work_directory("./work/").unwrap();
        assert_eq!(manager.root_data_work_directory(), "./work/");
        let too_long = "d".repeat(ROOT_WORK_DIR_CAPACITY + 1);
        let result = manager.set_root_data_work_directory(&too_long);
        let is_too_long = matches!(result, Err(ConfigError::RootDataWorkDirectoryTooLong(256)));
        assert!(is_too_long);
        assert_eq!(manager.root_data_work_directory(), "./work/");
    }

    #[test]
    fn instance_is_shared() {
        let first = ConfigurationManager::instance();
        let second = ConfigurationManager::instance();
        assert!(std::ptr::eq(first, second));
    }

    #[test]
    fn constants() {
        assert_eq!(ROOT_DATAIN_DIRECTORY, "./datain/");
        assert_eq!(ROOT_DATAREF_DIRECTORY, "./dataref/");
        const { assert!(!IS_ZEROMQ_MULTIPART_MESSAGE) };
    }
}
