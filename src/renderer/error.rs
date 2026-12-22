//! Everything that can go wrong while starting the renderer.

/// Why the renderer could not start.
///
/// Each variant is one kind of failure, so a caller can `match` on it and
/// react differently (for example, show a "your GPU is not supported" dialog
/// for `NoAdapter`). `#[error("...")]` is the message a person reads;
/// `#[from]` keeps the original wgpu error as the cause, and lets the `?`
/// operator convert that wgpu error into this type automatically.
#[derive(Debug, thiserror::Error)]
pub enum RendererError {
    #[error("could not create a drawing surface for the window")]
    Surface(#[from] wgpu::CreateSurfaceError),

    #[error("no graphics card (GPU) can draw to this window")]
    NoAdapter(#[from] wgpu::RequestAdapterError),

    #[error("the graphics card (GPU) refused to start")]
    NoDevice(#[from] wgpu::RequestDeviceError),

    #[error("the graphics card (GPU) does not support drawing to this window")]
    SurfaceNotSupported,

    #[error("the image is {width}x{height} pixels, but the limit is {max}x{max}")]
    TextureTooLarge { width: u32, height: u32, max: u32 },
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    #[test]
    fn wgpu_error_is_kept_as_the_cause() {
        let error = RendererError::from(wgpu::RequestAdapterError::EnvNotSet);
        assert_eq!(
            error.to_string(),
            "no graphics card (GPU) can draw to this window"
        );
        // The original wgpu error is still there, one step down the chain.
        assert!(error.source().is_some());
    }

    #[test]
    fn errors_without_a_cause_end_the_chain() {
        assert!(RendererError::SurfaceNotSupported.source().is_none());
    }

    #[test]
    fn anyhow_prints_the_whole_chain() {
        // `{:#}` prints every message from the outside in, joined by ": ".
        let error = anyhow::Error::new(RendererError::from(wgpu::RequestAdapterError::EnvNotSet))
            .context("could not start the renderer");
        let message = format!("{error:#}");
        assert!(message.starts_with(
            "could not start the renderer: no graphics card (GPU) can draw to this window: "
        ));
    }
}
