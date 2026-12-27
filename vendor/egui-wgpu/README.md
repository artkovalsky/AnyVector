> **AnyVector:** this is egui-wgpu 0.37.0 from crates.io (MIT OR Apache-2.0) with one addition, `RendererOptions::without_sampler`:
> a shader that reads the texels itself instead of using a sampler (`src/sample_software.wgsl`). The software adapter of
> Windows (WARP) takes about 3 times as long to draw AnyVector's window with a sampler; the picture looks the same. Search for "AnyVector patch".

# egui-wgpu

[![Latest version](https://img.shields.io/crates/v/egui-wgpu.svg)](https://crates.io/crates/egui-wgpu)
[![Documentation](https://docs.rs/egui-wgpu/badge.svg)](https://docs.rs/egui-wgpu)
![MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Apache](https://img.shields.io/badge/license-Apache-blue.svg)

This crates provides bindings between [`egui`](https://github.com/emilk/egui) and [wgpu](https://crates.io/crates/wgpu).

This was originally hosted at https://github.com/hasenbanck/egui_wgpu_backend
