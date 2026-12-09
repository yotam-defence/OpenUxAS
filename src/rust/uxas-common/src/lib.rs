//! Common configuration, XML parsing and shared types for UxAS.
//!
//! This crate is the Rust port of the Ada package hierarchy `UxAS.Common`
//! (`src/ada/src/common`):
//!
//! * [`string_constant`] - the XML element/attribute names, content types,
//!   message groups and LMCP network socket addresses used throughout UxAS
//!   (`UxAS.Common.String_Constant` and its children).
//! * [`sentinel_serial_buffer`] - the sentinel framing used to delimit
//!   payloads on serial links (`UxAS.Common.Sentinel_Serial_Buffers`).
//! * [`configuration_manager`] - loading of the base UxAS XML configuration
//!   and extraction of the enabled bridges and services
//!   (`UxAS.Common.Configuration_Manager`).
//!
//! The crate deliberately depends only on `std`, `roxmltree` and `thiserror`.

pub mod configuration_manager;
pub mod sentinel_serial_buffer;
pub mod string_constant;
