use super::{MAX_DECODE_BYTES, MAX_EDGE};
use image::{DynamicImage, RgbaImage};
use std::ptr::null;
use windows::Win32::{
    Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory, IWICPalette,
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    },
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    },
    UI::Shell::SHCreateMemStream,
};

struct Apartment;

impl Apartment {
    fn enter() -> anyhow::Result<Self> {
        // SAFETY: this task decodes synchronously on one worker thread.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matched to the successful initialization on this thread.
        unsafe { CoUninitialize() };
    }
}

pub(super) fn decode(bytes: &[u8]) -> anyhow::Result<DynamicImage> {
    let _apartment = Apartment::enter()?;
    // SAFETY: COM is initialized and the class ID identifies the WIC factory.
    let factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }?;
    // SAFETY: the slice is valid during the call, which copies it into an IStream.
    let stream = unsafe { SHCreateMemStream(Some(bytes)) }
        .ok_or_else(|| anyhow::anyhow!("Could not buffer AVIF image"))?;
    // SAFETY: the stream is initialized. A null vendor lets WIC choose the installed codec.
    let decoder = unsafe {
        factory.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)
    }?;
    // SAFETY: the decoder is initialized and validates the index.
    let source = unsafe { decoder.GetFrame(0) }?;
    let (mut width, mut height) = (0, 0);
    // SAFETY: both size outputs are valid for the duration of the call.
    unsafe { source.GetSize(&mut width, &mut height) }?;
    anyhow::ensure!(
        width <= MAX_EDGE && height <= MAX_EDGE,
        "Background dimensions exceed the decode limit"
    );
    let bytes = u64::from(width) * u64::from(height) * 4;
    anyhow::ensure!(
        bytes <= MAX_DECODE_BYTES,
        "Background exceeds the memory limit"
    );
    // SAFETY: the factory is initialized in this apartment.
    let convert = unsafe { factory.CreateFormatConverter() }?;
    // SAFETY: the decoder retains the frame and no indexed color palette is requested.
    unsafe {
        convert.Initialize(
            &source,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.,
            WICBitmapPaletteTypeCustom,
        )
    }?;
    let mut rgba = vec![0; bytes as usize];
    // SAFETY: the full frame fits in the validated tightly packed pixel buffer.
    unsafe { convert.CopyPixels(null(), width * 4, &mut rgba) }?;
    RgbaImage::from_raw(width, height, rgba)
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| anyhow::anyhow!("Invalid AVIF dimensions"))
}
