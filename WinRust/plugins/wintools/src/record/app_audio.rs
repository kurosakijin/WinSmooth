use super::sound::Device;
use std::{sync::mpsc, time::Duration};
use windows::{core::*, Win32::{Media::Audio::*, System::{Com::{BLOB, StructuredStorage::PROPVARIANT}, Variant::VT_BLOB}}};

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

// No endpoint fallback. Reopening the default output would leak unrelated apps into the recording.
pub(super) unsafe fn open(pid: u32) -> Option<Device> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // The blob borrows stack storage. PropVariantClear would try to free it with CoTaskMemFree.
    let mut variant = std::mem::ManuallyDrop::new(PROPVARIANT::default());
    let value = &mut *variant.Anonymous.Anonymous;
    value.vt = VT_BLOB;
    value.Anonymous.blob = BLOB {
        cbSize: size_of_val(&params) as u32, pBlobData: std::ptr::addr_of_mut!(params).cast(),
    };
    let (tx, rx) = mpsc::channel();
    let ready: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
    let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID,
        Some(&*variant), &ready).ok()?;
    rx.recv_timeout(Duration::from_secs(6)).ok()?;
    let (mut status, mut object) = (HRESULT(0), None);
    op.GetActivateResult(&mut status, &mut object).ok()?;
    status.ok().ok()?;
    Device::start(object?.cast().ok()?, AUDCLNT_STREAMFLAGS_LOOPBACK, None)
}
