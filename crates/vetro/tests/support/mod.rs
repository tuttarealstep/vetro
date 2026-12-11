use std::sync::Arc;

use gpui::HeadlessAppContext;

pub fn headless_app() -> HeadlessAppContext {
    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("IBM Plex Sans"));
    HeadlessAppContext::with_platform(text, Arc::new(()), || {
        #[cfg(windows)]
        {
            Ok(Some(Box::new(gpui_renderer_d3d11::D3D11HeadlessRenderer::new()?)))
        }
        #[cfg(not(windows))]
        {
            gpui_platform::current_headless_renderer()
        }
    })
}
