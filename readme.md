# Nova Browser (`alpha1.0.0`)

Rust 2024 GPU-accelerated minimal browser shell built with `winit` 0.30, `wgpu` 31 SDF instanced UI rendering, adaptive 120Hz/30Hz/0Hz tab freezing (`WaitUntil`), background `ureq` fetching with `AdBlocker`, and low-storage/low-RAM release tuning.

## Controls

- `1`–`4` or left-click tabs: Switch active tab
- Mouse wheel: Inertial scrolling clamped to viewport bounds
- `R`: Reload current tab (`https://www.google.com`)

## Build & Run

~~~powershell
cargo run --release
~~~

## Release Checksum (SHA-256)

- `target\release\nova-browser.exe`: `984b5ffa5e0c1606729f5ffa3ebd5367d24336be36020bbaea4a33d94fc7988e`
