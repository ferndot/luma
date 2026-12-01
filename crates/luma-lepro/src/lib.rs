//! Lepro lamps over Lepro's cloud (REST login, then MQTT over TLS with a client certificate).
//! Only B-series lamps (such as the TB1 treble-clef lamp) are supported, as one whole-light segment.
pub mod cloud;
pub mod light;
pub mod protocol;
