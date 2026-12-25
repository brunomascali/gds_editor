use std::path::Path;

use gpui_kit::Window;

const DRIVER_VARIABLE: &str = "GALLIUM_DRIVER";
const WSL_DRIVER: &str = "d3d12";

pub fn prefer_hardware_on_wsl() {
    let is_wsl_with_gpu = Path::new("/dev/dxg").exists() && !Path::new("/dev/dri").exists();
    if is_wsl_with_gpu && std::env::var_os(DRIVER_VARIABLE).is_none() {
        unsafe { std::env::set_var(DRIVER_VARIABLE, WSL_DRIVER) };
    }
}

pub fn is_available(window: &Window) -> bool {
    window
        .gpu_specs()
        .is_none_or(|specs| !specs.is_software_emulated)
}
