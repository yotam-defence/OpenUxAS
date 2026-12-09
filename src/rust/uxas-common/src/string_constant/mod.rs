//! String constants used by UxAS (`UxAS.Common.String_Constant`).
//!
//! The values are identical to those of the Ada (and C++ `UxAS_String.h`)
//! originals. Ada identifiers are converted to `SCREAMING_SNAKE_CASE`; the
//! Ada name `SType` (the string `"Type"`) becomes [`S_TYPE`].

pub mod content_type;
pub mod lmcp_network_socket_address;
pub mod message_group;

pub const ALIAS: &str = "Alias";
pub const ALWAYS_SEND_POSITION: &str = "AlwaysSendPosition";
pub const BAUD_RATE: &str = "BaudRate";
pub const BRIDGE: &str = "Bridge";
pub const COMPONENT: &str = "Component";
pub const COMPONENT_MANAGER: &str = "ComponentManager";
pub const COMPONENTS: &str = "Components";
pub const CONSOLE_LOGGER_SEVERITY_LEVEL: &str = "ConsoleLoggerSeverityLevel";
pub const ENTITY_ID: &str = "EntityID";
pub const ENTITY_TYPE: &str = "EntityType";
pub const FILTER_TYPE: &str = "FilterType";
pub const GAP_TIME_MS: &str = "GapTime_ms";
pub const IS_DATA_TIMESTAMP: &str = "isDataTimestamp";
pub const IS_LOGGING_THREAD_ID: &str = "isLoggingThreadId";
pub const LOG_FILE_MESSAGE_COUNT_LIMIT: &str = "LogFileMessageCountLimit";
pub const MAIN_FILE_LOGGER_SEVERITY_LEVEL: &str = "MainFileLoggerSeverityLevel";
pub const MESSAGE_GROUP: &str = "MessageGroup";
pub const MESSAGE_TYPE: &str = "MessageType";
pub const NETWORK_DEVICE: &str = "NetworkDevice";
pub const ZYRE_ENDPOINT: &str = "ZyreEndpoint";
pub const GOSSIP_ENDPOINT: &str = "GossipEndpoint";
pub const GOSSIP_BIND: &str = "GossipBind";
pub const RECEIVE_ENTITY_ID: &str = "ReceiveEntityId";
pub const RUN_DURATION_S: &str = "RunDuration_s";
pub const SEND_ADDRESS: &str = "SendAddress";
pub const SEND_CONTENT_TYPE: &str = "SendContentType";
pub const SEND_DESCRIPTOR: &str = "SendDescriptor";
pub const SEND_MESSAGES: &str = "SendMessages";
pub const SEND_SOURCE_ENTITY_ID: &str = "SendSourceEntityId";
pub const SEND_SOURCE_GROUP: &str = "SendSourceGroup";
pub const SEND_SOURCE_SERVICE_ID: &str = "SendSourceServiceId";
pub const SERIAL_PORT_ADDRESS: &str = "SerialPortAddress";
pub const SERIAL_POLL_WAIT_TIME_US: &str = "SerialPollWaitTime_us";
pub const SERIAL_TIMEOUT_MS: &str = "SerialTimeout_ms";
pub const SERVER: &str = "Server";
pub const SERVICE: &str = "Service";
pub const START_DELAY_MS: &str = "StartDelay_ms";
pub const SUBSCRIBE_TO_EXTERNAL_MESSAGE: &str = "SubscribeToExternalMessage";
pub const SUBSCRIBE_TO_MESSAGE: &str = "SubscribeToMessage";
pub const TCP_ADDRESS: &str = "TcpAddress";
pub const TRANSFORM_RECEIVED_MESSAGE: &str = "TransformReceivedMessage";
pub const S_TYPE: &str = "Type";
pub const UAV: &str = "UAV";
pub const UXAS: &str = "UxAS";
