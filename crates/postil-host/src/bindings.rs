//! Host-side bindings generated from the SDK's WIT contract.

wasmtime::component::bindgen!({
    path: "../postil-sdk/wit",
    world: "extension",
    additional_derives: [PartialEq],
});

pub use postil::ext::host;
pub use postil::ext::types::*;
