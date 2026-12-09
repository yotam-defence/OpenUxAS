//! Launching of the configured services (`Launch_Services` and
//! `Get_LMCP_Socket_Addresses` in `uxas_ada.adb`).
//!
//! The services themselves are not part of this crate. The launch logic is
//! written against the [`Service`] and [`ServiceFactory`] traits, the
//! equivalents of the Ada `Any_Service` and `Instantiate_Service`, so that it
//! can be exercised without them (see [`DryRunFactory`]).

use std::io::{self, Write};

use thiserror::Error;
use uxas_common::configuration_manager::XmlElement;
use uxas_common::string_constant::S_TYPE;

/// The type of the bridge whose addresses are used to talk to the rest of UxAS.
pub const PUBLISH_PULL_BRIDGE_TYPE: &str = "LmcpObjectNetworkPublishPullBridge";
/// Bridge attribute holding the address messages from the hub are published on.
const ADDRESS_PUB: &str = "AddressPUB";
/// Bridge attribute holding the address messages to the hub are pulled from.
const ADDRESS_PULL: &str = "AddressPULL";

/// A service that can be configured, initialized and started.
pub trait Service {
    /// Configure the service from its XML node (`Configure_Service`). Returns
    /// false on failure.
    fn configure_service(
        &mut self,
        parent_of_work_directory: &str,
        service_xml_node: &XmlElement,
    ) -> bool;

    /// Initialize and start the service (`Initialize_And_Start`). Returns
    /// false on failure.
    fn initialize_and_start(&mut self) -> bool;
}

/// Creates services from their type name.
pub trait ServiceFactory {
    /// Create the service of type `service_type_name`, or `None` if there is
    /// no such service (`Instantiate_Service`).
    fn instantiate_service(&self, service_type_name: &str) -> Option<Box<dyn Service>>;
}

/// A service that does nothing and always succeeds.
#[derive(Debug, Default)]
pub struct DryRunService;

impl Service for DryRunService {
    fn configure_service(&mut self, _parent: &str, _service_xml_node: &XmlElement) -> bool {
        true
    }

    fn initialize_and_start(&mut self) -> bool {
        true
    }
}

/// A factory that accepts every service type and creates [`DryRunService`]s.
#[derive(Debug, Default)]
pub struct DryRunFactory;

impl ServiceFactory for DryRunFactory {
    fn instantiate_service(&self, _service_type_name: &str) -> Option<Box<dyn Service>> {
        Some(Box::new(DryRunService))
    }
}

/// A factory without any service: the services of UxAS are not ported to Rust
/// yet, so every instantiation fails.
#[derive(Debug, Default)]
pub struct UnavailableServices;

impl ServiceFactory for UnavailableServices {
    fn instantiate_service(&self, _service_type_name: &str) -> Option<Box<dyn Service>> {
        None
    }
}

/// Why launching the services failed. The messages are those printed by the
/// Ada launcher.
#[derive(Debug, Error)]
pub enum LaunchError {
    /// The service type is unknown.
    #[error("Could not Instantiate_Service for {0}")]
    Instantiate(String),
    /// The service rejected its configuration.
    #[error("Could not Configure_Service for {0}")]
    Configure(String),
    /// The service could not be initialized and started.
    #[error("Could not Initialize_And_Start {0}")]
    Start(String),
    /// Writing the progress messages failed.
    #[error("could not write output: {0}")]
    Io(#[from] io::Error),
}

/// Instantiate, configure, initialize, and start each service of `services`,
/// the `UxAS` element returned by `ConfigurationManager::enabled_services`,
/// in order. Stops at the first failure.
///
/// For each started service a line is written to `out`:
/// `Successfully launched <Type>`, or, if `dry_run` is set,
/// `Would launch <Type> (<attributes>)`. Returns the started services.
pub fn launch_services(
    services: &XmlElement,
    factory: &dyn ServiceFactory,
    parent_of_work_directory: &str,
    dry_run: bool,
    out: &mut dyn Write,
) -> Result<Vec<Box<dyn Service>>, LaunchError> {
    let mut launched = Vec::new();
    for node in &services.children {
        let type_name = node.attribute_or_empty(S_TYPE);
        let mut service = match factory.instantiate_service(type_name) {
            Some(service) => service,
            None => return Err(LaunchError::Instantiate(type_name.to_owned())),
        };
        if !service.configure_service(parent_of_work_directory, node) {
            return Err(LaunchError::Configure(type_name.to_owned()));
        }
        if !service.initialize_and_start() {
            return Err(LaunchError::Start(type_name.to_owned()));
        }
        if dry_run {
            let details = describe_attributes(node);
            writeln!(out, "Would launch {type_name}{details}")?;
        } else {
            writeln!(out, "Successfully launched {type_name}")?;
        }
        launched.push(service);
    }
    Ok(launched)
}

/// The attributes of `service` other than its type, as ` (A="x", B="y")`, or
/// the empty string if there are none.
fn describe_attributes(service: &XmlElement) -> String {
    let attributes = &service.attributes;
    let parts: Vec<String> = attributes
        .iter()
        .filter(|(name, _)| name != S_TYPE)
        .map(|(name, value)| format!("{name}=\"{value}\""))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

/// The addresses of the publish/pull bridge. Both are empty if the
/// configuration has no such bridge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BridgeAddresses {
    /// The `AddressPUB` attribute: where messages from the message hub are
    /// published.
    pub pub_address: String,
    /// The `AddressPULL` attribute: where messages to the message hub are
    /// pulled from.
    pub pull_address: String,
}

impl BridgeAddresses {
    /// True if both addresses are known.
    pub fn is_complete(&self) -> bool {
        !self.pub_address.is_empty() && !self.pull_address.is_empty()
    }
}

/// Find the first [`PUBLISH_PULL_BRIDGE_TYPE`] bridge among the children of
/// `bridges` and return its `AddressPUB` and `AddressPULL` attributes
/// (`Get_LMCP_Socket_Addresses`). The addresses found are also written to
/// `out`.
pub fn get_lmcp_socket_addresses(
    bridges: &XmlElement,
    out: &mut dyn Write,
) -> io::Result<BridgeAddresses> {
    for node in &bridges.children {
        if node.attribute_or_empty(S_TYPE) == PUBLISH_PULL_BRIDGE_TYPE {
            let pub_address = node.attribute_or_empty(ADDRESS_PUB).to_owned();
            let pull_address = node.attribute_or_empty(ADDRESS_PULL).to_owned();
            writeln!(out, "Found bridge addressPUB:  \"{pub_address}\"")?;
            writeln!(out, "Found bridge addressPULL: \"{pull_address}\"")?;
            return Ok(BridgeAddresses {
                pub_address,
                pull_address,
            });
        }
    }
    Ok(BridgeAddresses::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uxas_common::configuration_manager::ConfigurationManager;

    const CONFIG: &str = r#"<UxAS EntityID="1" EntityType="t">
        <Bridge Type="LmcpObjectNetworkTcpBridge" TcpAddress="tcp://127.0.0.1:5555"/>
        <Bridge Type="LmcpObjectNetworkPublishPullBridge"
                AddressPUB="tcp://127.0.0.1:5560" AddressPULL="tcp://127.0.0.1:5561"/>
        <Service Type="Alpha" Key="value" Other="2"/>
        <Service Type="Beta"/>
        <Service Type="Gamma"/>
    </UxAS>"#;

    fn manager() -> ConfigurationManager {
        let mut manager = ConfigurationManager::new();
        manager.load_base_xml_string(CONFIG).unwrap();
        manager
    }

    struct FakeService {
        configure_ok: bool,
        start_ok: bool,
    }

    impl Service for FakeService {
        fn configure_service(&mut self, parent: &str, _service_xml_node: &XmlElement) -> bool {
            assert_eq!(parent, "./datawork/");
            self.configure_ok
        }

        fn initialize_and_start(&mut self) -> bool {
            self.start_ok
        }
    }

    struct FakeFactory {
        known: &'static [&'static str],
        configure_ok: bool,
        start_ok: bool,
    }

    impl ServiceFactory for FakeFactory {
        fn instantiate_service(&self, service_type_name: &str) -> Option<Box<dyn Service>> {
            let known = self.known.contains(&service_type_name);
            let service = FakeService {
                configure_ok: self.configure_ok,
                start_ok: self.start_ok,
            };
            let boxed: Box<dyn Service> = Box::new(service);
            known.then_some(boxed)
        }
    }

    fn output(buffer: Vec<u8>) -> String {
        String::from_utf8(buffer).unwrap()
    }

    #[test]
    fn launches_services_in_order() {
        let services = manager().enabled_services().unwrap();
        let factory = FakeFactory {
            known: &["Alpha", "Beta", "Gamma"],
            configure_ok: true,
            start_ok: true,
        };
        let mut buffer: Vec<u8> = Vec::new();
        let work_dir = "./datawork/";
        let result = launch_services(&services, &factory, work_dir, false, &mut buffer);
        assert_eq!(result.unwrap().len(), 3);
        let expected = "Successfully launched Alpha\n\
                        Successfully launched Beta\n\
                        Successfully launched Gamma\n";
        assert_eq!(output(buffer), expected);
    }

    #[test]
    fn stops_at_an_unknown_service() {
        let services = manager().enabled_services().unwrap();
        let factory = FakeFactory {
            known: &["Alpha"],
            configure_ok: true,
            start_ok: true,
        };
        let mut buffer: Vec<u8> = Vec::new();
        let work_dir = "./datawork/";
        let result = launch_services(&services, &factory, work_dir, false, &mut buffer);
        let message = result.err().unwrap().to_string();
        assert_eq!(message, "Could not Instantiate_Service for Beta");
        assert_eq!(output(buffer), "Successfully launched Alpha\n");
    }

    #[test]
    fn reports_configure_and_start_failures() {
        let services = manager().enabled_services().unwrap();
        let work_dir = "./datawork/";
        let known: &'static [&'static str] = &["Alpha", "Beta", "Gamma"];

        let factory = FakeFactory {
            known,
            configure_ok: false,
            start_ok: true,
        };
        let mut buffer: Vec<u8> = Vec::new();
        let result = launch_services(&services, &factory, work_dir, false, &mut buffer);
        let message = result.err().unwrap().to_string();
        assert_eq!(message, "Could not Configure_Service for Alpha");
        assert!(buffer.is_empty());

        let factory = FakeFactory {
            known,
            configure_ok: true,
            start_ok: false,
        };
        let result = launch_services(&services, &factory, work_dir, false, &mut buffer);
        let message = result.err().unwrap().to_string();
        assert_eq!(message, "Could not Initialize_And_Start Alpha");
    }

    #[test]
    fn dry_run_lists_services_with_attributes() {
        let services = manager().enabled_services().unwrap();
        let mut buffer: Vec<u8> = Vec::new();
        let work_dir = "./datawork/";
        let result = launch_services(&services, &DryRunFactory, work_dir, true, &mut buffer);
        assert_eq!(result.unwrap().len(), 3);
        let expected = "Would launch Alpha (Key=\"value\", Other=\"2\")\n\
                        Would launch Beta\n\
                        Would launch Gamma\n";
        assert_eq!(output(buffer), expected);
    }

    #[test]
    fn unavailable_services_cannot_be_instantiated() {
        let services = manager().enabled_services().unwrap();
        let mut buffer: Vec<u8> = Vec::new();
        let result = launch_services(&services, &UnavailableServices, "", false, &mut buffer);
        let error = result.err().unwrap();
        assert!(matches!(error, LaunchError::Instantiate(_)));
    }

    #[test]
    fn finds_publish_pull_bridge_addresses() {
        let bridges = manager().enabled_bridges().unwrap();
        let mut buffer: Vec<u8> = Vec::new();
        let addresses = get_lmcp_socket_addresses(&bridges, &mut buffer).unwrap();
        assert!(addresses.is_complete());
        assert_eq!(addresses.pub_address, "tcp://127.0.0.1:5560");
        assert_eq!(addresses.pull_address, "tcp://127.0.0.1:5561");
        let expected = "Found bridge addressPUB:  \"tcp://127.0.0.1:5560\"\n\
                        Found bridge addressPULL: \"tcp://127.0.0.1:5561\"\n";
        assert_eq!(output(buffer), expected);
    }

    #[test]
    fn no_publish_pull_bridge_gives_empty_addresses() {
        let xml = r#"<UxAS EntityID="1" EntityType="t"><Bridge Type="Other"/></UxAS>"#;
        let mut manager = ConfigurationManager::new();
        manager.load_base_xml_string(xml).unwrap();
        let bridges = manager.enabled_bridges().unwrap();
        let mut buffer: Vec<u8> = Vec::new();
        let addresses = get_lmcp_socket_addresses(&bridges, &mut buffer).unwrap();
        assert!(!addresses.is_complete());
        assert_eq!(addresses, BridgeAddresses::default());
        assert!(buffer.is_empty());
    }
}
