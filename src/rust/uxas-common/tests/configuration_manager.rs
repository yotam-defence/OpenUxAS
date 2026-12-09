//! Integration tests of the configuration manager against the example
//! configurations of the repository, plus the port of the Ada
//! `test_configuration_manager.adb`.

use std::path::{Path, PathBuf};

use uxas_common::configuration_manager::{ConfigError, ConfigurationManager};

/// The path of a file below the `examples` directory of the repository.
fn example(relative: &str) -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.join("../../../examples").join(relative)
}

struct Golden {
    path: &'static str,
    entity_type: &'static str,
    services: usize,
    bridges: usize,
    first_service: &'static str,
}

const GOLDEN: &[Golden] = &[
    Golden {
        path: "00_Template/cfg_Template.xml",
        entity_type: "Aircraft",
        services: 15,
        bridges: 1,
        first_service: "Test_SimulationTime",
    },
    Golden {
        path: "01_HelloWorld/cfg_HelloWorld.xml",
        entity_type: "None",
        services: 2,
        bridges: 0,
        first_service: "HelloWorld",
    },
    Golden {
        path: "02_Example_WaterwaySearch/cfg_WaterwaySearch.xml",
        entity_type: "Aircraft",
        services: 13,
        bridges: 3,
        first_service: "StatusReportService",
    },
    Golden {
        path: "02a_Ada_WaterwaySearch/cfg_ada.xml",
        entity_type: "Aircraft",
        services: 1,
        bridges: 1,
        first_service: "AutomationRequestValidatorService",
    },
    Golden {
        path: "02c_Ada_ARV_RA_WaterwaySearch/cfg_ada.xml",
        entity_type: "Aircraft",
        services: 2,
        bridges: 1,
        first_service: "AutomationRequestValidatorService",
    },
    Golden {
        path: "02d_Ada_WPM_WaterwaySearch/cfg_ada.xml",
        entity_type: "Aircraft",
        services: 3,
        bridges: 1,
        first_service: "AutomationRequestValidatorService",
    },
    Golden {
        path: "05a_Ada_AssignTasks/cfg_ada.xml",
        entity_type: "Aircraft",
        services: 1,
        bridges: 1,
        first_service: "AssignmentTreeBranchBoundService",
    },
    Golden {
        path: "99_Tasks/BlockadeTask/cfg_BlockadeTask.xml",
        entity_type: "Aircraft",
        services: 15,
        bridges: 1,
        first_service: "TaskManagerService",
    },
    Golden {
        path: "99_Tasks/CordonTask/cfg_CordonTask.xml",
        entity_type: "Aircraft",
        services: 14,
        bridges: 0,
        first_service: "OsmPlannerService",
    },
];

#[test]
fn example_configurations_parse_as_expected() {
    for golden in GOLDEN {
        let path = golden.path;
        let mut manager = ConfigurationManager::new();
        let loaded = manager.load_base_xml_file(&example(path));
        assert!(loaded.is_ok(), "{path}: {loaded:?}");
        assert_eq!(manager.entity_id(), 100, "{path}");
        assert_eq!(manager.entity_type(), golden.entity_type, "{path}");

        let services = manager.enabled_services().unwrap();
        assert_eq!(services.name, "UxAS");
        assert_eq!(services.attribute("FormatVersion"), Some("1.0"));
        assert_eq!(services.attribute("EntityID"), Some("100"));
        assert_eq!(services.children.len(), golden.services, "{path}");
        let all_services = services.children.iter().all(|c| c.name == "Service");
        assert!(all_services, "{path}");
        let first = services.children[0].attribute("Type");
        assert_eq!(first, Some(golden.first_service), "{path}");

        let bridges = manager.enabled_bridges().unwrap();
        assert_eq!(bridges.children.len(), golden.bridges, "{path}");
        let all_bridges = bridges.children.iter().all(|c| c.name == "Bridge");
        assert!(all_bridges, "{path}");
    }
}

#[test]
fn publish_pull_bridge_addresses_and_attributes() {
    let mut manager = ConfigurationManager::new();
    let path = example("02a_Ada_WaterwaySearch/cfg_ada.xml");
    manager.load_base_xml_file(&path).unwrap();

    let bridges = manager.enabled_bridges().unwrap();
    let bridge = &bridges.children[0];
    let kind = bridge.attribute("Type");
    assert_eq!(kind, Some("LmcpObjectNetworkPublishPullBridge"));
    let publish = bridge.attribute("AddressPUB");
    assert_eq!(publish, Some("tcp://127.0.0.1:5560"));
    let pull = bridge.attribute("AddressPULL");
    assert_eq!(pull, Some("tcp://127.0.0.1:5561"));
    assert_eq!(bridge.children.len(), 52);
    for child in &bridge.children {
        assert_eq!(child.name, "SubscribeToMessage");
    }
}

#[test]
fn service_attributes_are_preserved_in_order() {
    let mut manager = ConfigurationManager::new();
    let path = example("01_HelloWorld/cfg_HelloWorld.xml");
    manager.load_base_xml_file(&path).unwrap();

    let services = manager.enabled_services().unwrap();
    let second = &services.children[1];
    let expected = [
        ("Type", "HelloWorld"),
        ("StringToSend", "Hello from #2"),
        ("SendPeriod_ms", "5001"),
    ];
    assert_eq!(second.attributes.len(), expected.len());
    for (attribute, (name, value)) in second.attributes.iter().zip(expected) {
        assert_eq!(attribute.0, name);
        assert_eq!(attribute.1, value);
    }
}

#[test]
fn missing_example_is_an_error() {
    let mut manager = ConfigurationManager::new();
    let result = manager.load_base_xml_file(&example("no/such/cfg.xml"));
    assert!(matches!(result, Err(ConfigError::Io(_, _))));
    assert!(!manager.is_loaded());
}

/// Port of `src/ada/src/tests/test_configuration_manager.adb`, which loads
/// `cfg_WaterwaySearch.xml` and prints the entity ID and type.
#[test]
fn ada_test_configuration_manager() {
    let mut manager = ConfigurationManager::new();
    let path = example("02_Example_WaterwaySearch/cfg_WaterwaySearch.xml");
    let result = manager.load_base_xml_file(&path);
    assert!(result.is_ok());
    assert_eq!(manager.entity_id(), 100);
    assert_eq!(manager.entity_type(), "Aircraft");
}
