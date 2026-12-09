//! Checks the string constants against the values of the Ada package.

use uxas_common::string_constant::{
    self as sc, content_type, lmcp_network_socket_address as address, message_group,
};

#[test]
fn content_types() {
    assert_eq!(content_type::JSON, "json");
    assert_eq!(content_type::LMCP, "lmcp");
    assert_eq!(content_type::TEXT, "text");
    assert_eq!(content_type::XML, "xml");
}

#[test]
fn message_groups() {
    assert_eq!(message_group::RADAR_FILTER, "RadarFilter");
    assert_eq!(message_group::VICS_LOGGER, "VicsLogger");
    let aircraft = message_group::AIRCRAFT_PATH_PLANNER;
    assert_eq!(aircraft, "AircraftPathPlanner");
    let ground = message_group::GROUND_PATH_PLANNER;
    assert_eq!(ground, "GroundPathPlanner");
    let partial = message_group::PARTIAL_AIR_VEHICLE_STATE;
    assert_eq!(partial, "PartialAirVehicleState");
}

#[test]
fn xml_names() {
    assert_eq!(sc::UXAS, "UxAS");
    assert_eq!(sc::SERVICE, "Service");
    assert_eq!(sc::BRIDGE, "Bridge");
    assert_eq!(sc::ENTITY_ID, "EntityID");
    assert_eq!(sc::ENTITY_TYPE, "EntityType");
    assert_eq!(sc::S_TYPE, "Type");
    assert_eq!(sc::GAP_TIME_MS, "GapTime_ms");
    assert_eq!(sc::RUN_DURATION_S, "RunDuration_s");
    assert_eq!(sc::SERIAL_POLL_WAIT_TIME_US, "SerialPollWaitTime_us");
    assert_eq!(sc::IS_DATA_TIMESTAMP, "isDataTimestamp");
    assert_eq!(sc::IS_LOGGING_THREAD_ID, "isLoggingThreadId");
}

/// All the addresses live in one test because the hub addresses are process
/// wide state.
#[test]
fn socket_addresses() {
    let thread_control = address::IN_PROC_THREAD_CONTROL;
    assert_eq!(thread_control, "inproc://thread_control");
    let configuration_hub = address::IN_PROC_CONFIGURATION_HUB;
    assert_eq!(configuration_hub, "inproc://configuration_hub");
    let manager_control = address::IN_PROC_MANAGER_THREAD_CONTROL;
    assert_eq!(manager_control, "inproc://manager_thread_control");

    let from_hub = address::in_proc_from_message_hub();
    assert_eq!(from_hub, "inproc://from_message_hub");
    let to_hub = address::in_proc_to_message_hub();
    assert_eq!(to_hub, "inproc://to_message_hub");

    address::set_in_proc_from_message_hub("tcp://127.0.0.1:5560");
    address::set_in_proc_to_message_hub("tcp://127.0.0.1:5561");
    let from_hub = address::in_proc_from_message_hub();
    assert_eq!(from_hub, "tcp://127.0.0.1:5560");
    let to_hub = address::in_proc_to_message_hub();
    assert_eq!(to_hub, "tcp://127.0.0.1:5561");
}
