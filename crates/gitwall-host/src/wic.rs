//! Reading picture files through Windows Imaging (PNG, JPEG and the other formats Windows knows).
use std::path::Path;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{GUID, HSTRING};

/// The imaging factory and the first frame of `path` converted to pixels of `format`. COM must be
/// started on the calling thread.
pub fn open(path: &Path, format: &GUID) -> windows::core::Result<(IWICImagingFactory, IWICFormatConverter)> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = wic.CreateDecoderFromFilename(
            &HSTRING::from(path.as_os_str()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let converter = wic.CreateFormatConverter()?;
        converter.Initialize(
            &decoder.GetFrame(0)?,
            format,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        Ok((wic, converter))
    }
}
