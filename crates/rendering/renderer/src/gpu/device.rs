use std::sync::Arc;

use wgpu::{Adapter, Buffer, BufferDescriptor, BufferUsages, Device, DeviceDescriptor, Limits, Queue};

use super::Signal;
use crate::RenderError;

/// An open graphics device that reports trouble instead of panicking.
pub struct Gpu {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) loss: Arc<Signal>,
    pub(crate) error: Arc<Signal>,
}

impl Gpu {
    pub async fn open(adapter: &Adapter, limits: Limits) -> Result<Self, RenderError> {
        let descriptor = DeviceDescriptor {
            label: Some("allsmith"),
            required_limits: limits.using_resolution(adapter.limits()),
            ..Default::default()
        };
        let (device, queue) =
            adapter.request_device(&descriptor).await.map_err(|error| RenderError::Unavailable(error.to_string()))?;

        let info = adapter.get_info();
        tracing::info!(adapter = info.name, backend = %info.backend, kind = ?info.device_type, "graphics device opened");

        let (loss, error) = (Arc::new(Signal::default()), Arc::new(Signal::default()));
        let raised = Arc::clone(&loss);
        device.set_device_lost_callback(move |reason, message| raised.raise(format!("{reason:?}: {message}")));

        // Without a handler, wgpu panics on any device error.
        let raised = Arc::clone(&error);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| raised.raise(error.to_string())));
        Ok(Self { device, queue, loss, error })
    }

    /// Unlike wgpu's own helper, this does not panic when the device is lost or out of memory.
    pub fn buffer(&self, label: &str, contents: &[u8], usage: BufferUsages) -> Buffer {
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: contents.len() as u64,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, contents);
        buffer
    }

    /// The first device error since the last call.
    pub fn take_error(&self) -> Result<(), RenderError> {
        self.error.take().map_or(Ok(()), |message| Err(RenderError::Failed(message)))
    }
}

impl Drop for Gpu {
    /// A browser frees what is only forgotten when it collects garbage, which can be much too late.
    fn drop(&mut self) {
        self.device.destroy();
    }
}
