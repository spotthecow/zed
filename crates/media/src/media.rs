#![allow(non_snake_case)]
#![allow(non_camel_case_types)]

pub mod bindings;

#[cfg(target_os = "macos")]
pub mod core_media {
    #![allow(non_snake_case)]

    pub use crate::bindings::{
        CMItemIndex, CMSampleTimingInfo, CMTime, CMTimeMake, CMVideoCodecType,
        kCMSampleAttachmentKey_NotSync, kCMTimeInvalid, kCMVideoCodecType_H264,
    };
    use anyhow::Result;
    use core_foundation::{
        array::{CFArray, CFArrayRef},
        base::{CFTypeID, OSStatus, TCFType},
        declare_TCFType,
        dictionary::CFDictionary,
        impl_CFTypeDescription, impl_TCFType,
        string::CFString,
    };
    use core_video::image_buffer::{CVImageBuffer, CVImageBufferRef};
    use std::{ffi::c_void, ptr};

    #[repr(C)]
    pub struct __CMSampleBuffer(c_void);
    // The ref type must be a pointer to the underlying struct.
    pub type CMSampleBufferRef = *const __CMSampleBuffer;

    declare_TCFType!(CMSampleBuffer, CMSampleBufferRef);
    impl_TCFType!(CMSampleBuffer, CMSampleBufferRef, CMSampleBufferGetTypeID);
    impl_CFTypeDescription!(CMSampleBuffer);

    impl CMSampleBuffer {
        pub fn attachments(&self) -> Vec<CFDictionary<CFString>> {
            unsafe {
                let attachments =
                    CMSampleBufferGetSampleAttachmentsArray(self.as_concrete_TypeRef(), true);
                CFArray::<CFDictionary>::wrap_under_get_rule(attachments)
                    .into_iter()
                    .map(|attachments| {
                        CFDictionary::wrap_under_get_rule(attachments.as_concrete_TypeRef())
                    })
                    .collect()
            }
        }

        pub fn image_buffer(&self) -> Option<CVImageBuffer> {
            unsafe {
                let ptr = CMSampleBufferGetImageBuffer(self.as_concrete_TypeRef());
                if ptr.is_null() {
                    None
                } else {
                    Some(CVImageBuffer::wrap_under_get_rule(ptr))
                }
            }
        }

        pub fn sample_timing_info(&self, index: usize) -> Result<CMSampleTimingInfo> {
            unsafe {
                let mut timing_info = CMSampleTimingInfo {
                    duration: kCMTimeInvalid,
                    presentationTimeStamp: kCMTimeInvalid,
                    decodeTimeStamp: kCMTimeInvalid,
                };
                let result = CMSampleBufferGetSampleTimingInfo(
                    self.as_concrete_TypeRef(),
                    index as CMItemIndex,
                    &mut timing_info,
                );
                anyhow::ensure!(
                    result == 0,
                    "error getting sample timing info, code {result}"
                );
                Ok(timing_info)
            }
        }

        pub fn format_description(&self) -> CMFormatDescription {
            unsafe {
                CMFormatDescription::wrap_under_get_rule(CMSampleBufferGetFormatDescription(
                    self.as_concrete_TypeRef(),
                ))
            }
        }

        pub fn data(&self) -> CMBlockBuffer {
            unsafe {
                CMBlockBuffer::wrap_under_get_rule(CMSampleBufferGetDataBuffer(
                    self.as_concrete_TypeRef(),
                ))
            }
        }
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMSampleBufferGetTypeID() -> CFTypeID;
        fn CMSampleBufferGetSampleAttachmentsArray(
            buffer: CMSampleBufferRef,
            create_if_necessary: bool,
        ) -> CFArrayRef;
        fn CMSampleBufferGetImageBuffer(buffer: CMSampleBufferRef) -> CVImageBufferRef;
        fn CMSampleBufferGetSampleTimingInfo(
            buffer: CMSampleBufferRef,
            index: CMItemIndex,
            timing_info_out: *mut CMSampleTimingInfo,
        ) -> OSStatus;
        fn CMSampleBufferGetFormatDescription(buffer: CMSampleBufferRef) -> CMFormatDescriptionRef;
        fn CMSampleBufferGetDataBuffer(sample_buffer: CMSampleBufferRef) -> CMBlockBufferRef;
    }

    #[repr(C)]
    pub struct __CMFormatDescription(c_void);
    pub type CMFormatDescriptionRef = *const __CMFormatDescription;

    declare_TCFType!(CMFormatDescription, CMFormatDescriptionRef);
    impl_TCFType!(
        CMFormatDescription,
        CMFormatDescriptionRef,
        CMFormatDescriptionGetTypeID
    );
    impl_CFTypeDescription!(CMFormatDescription);

    impl CMFormatDescription {
        pub fn h264_parameter_set_count(&self) -> usize {
            unsafe {
                let mut count = 0;
                let result = CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    self.as_concrete_TypeRef(),
                    0,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &mut count,
                    ptr::null_mut(),
                );
                assert_eq!(result, 0);
                count
            }
        }

        pub fn h264_parameter_set_at_index(&self, index: usize) -> Result<&[u8]> {
            unsafe {
                let mut bytes = ptr::null();
                let mut len = 0;
                let result = CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    self.as_concrete_TypeRef(),
                    index,
                    &mut bytes,
                    &mut len,
                    ptr::null_mut(),
                    ptr::null_mut(),
                );
                anyhow::ensure!(result == 0, "error getting parameter set, code: {result}");
                Ok(std::slice::from_raw_parts(bytes, len))
            }
        }
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMFormatDescriptionGetTypeID() -> CFTypeID;
        fn CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
            video_desc: CMFormatDescriptionRef,
            parameter_set_index: usize,
            parameter_set_pointer_out: *mut *const u8,
            parameter_set_size_out: *mut usize,
            parameter_set_count_out: *mut usize,
            NALUnitHeaderLengthOut: *mut isize,
        ) -> OSStatus;
    }

    #[repr(C)]
    pub struct __CMBlockBuffer(c_void);
    pub type CMBlockBufferRef = *const __CMBlockBuffer;

    declare_TCFType!(CMBlockBuffer, CMBlockBufferRef);
    impl_TCFType!(CMBlockBuffer, CMBlockBufferRef, CMBlockBufferGetTypeID);
    impl_CFTypeDescription!(CMBlockBuffer);

    impl CMBlockBuffer {
        pub fn bytes(&self) -> &[u8] {
            unsafe {
                let mut bytes = ptr::null();
                let mut len = 0;
                let result = CMBlockBufferGetDataPointer(
                    self.as_concrete_TypeRef(),
                    0,
                    &mut 0,
                    &mut len,
                    &mut bytes,
                );
                assert!(result == 0, "could not get block buffer data");
                std::slice::from_raw_parts(bytes, len)
            }
        }
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMBlockBufferGetTypeID() -> CFTypeID;
        fn CMBlockBufferGetDataPointer(
            buffer: CMBlockBufferRef,
            offset: usize,
            length_at_offset_out: *mut usize,
            total_length_out: *mut usize,
            data_pointer_out: *mut *const u8,
        ) -> OSStatus;
    }
}

#[cfg(target_os = "macos")]
pub mod core_video {
    #![allow(non_snake_case)]

    #[cfg(target_os = "macos")]
    use core_foundation::{
        base::{CFTypeID, TCFType},
        declare_TCFType, impl_CFTypeDescription, impl_TCFType,
    };
    #[cfg(target_os = "macos")]
    use std::ffi::c_void;

    use crate::bindings::{CVReturn, kCVReturnSuccess};
    pub use crate::bindings::{
        kCVPixelFormatType_32BGRA, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
        kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, kCVPixelFormatType_420YpCbCr8Planar,
    };
    use anyhow::Result;
    use core_foundation::{
        base::kCFAllocatorDefault, dictionary::CFDictionaryRef, mach_port::CFAllocatorRef,
    };
    use foreign_types::ForeignTypeRef;

    use metal::{MTLDevice, MTLPixelFormat};
    use std::ptr;

    #[repr(C)]
    pub struct __CVMetalTextureCache(c_void);
    pub type CVMetalTextureCacheRef = *const __CVMetalTextureCache;

    declare_TCFType!(CVMetalTextureCache, CVMetalTextureCacheRef);
    impl_TCFType!(
        CVMetalTextureCache,
        CVMetalTextureCacheRef,
        CVMetalTextureCacheGetTypeID
    );
    impl_CFTypeDescription!(CVMetalTextureCache);

    impl CVMetalTextureCache {
        /// # Safety
        ///
        /// metal_device must be valid according to CVMetalTextureCacheCreate
        pub unsafe fn new(metal_device: *mut MTLDevice) -> Result<Self> {
            let mut this = ptr::null();
            let result = unsafe {
                CVMetalTextureCacheCreate(
                    kCFAllocatorDefault,
                    ptr::null(),
                    metal_device,
                    ptr::null(),
                    &mut this,
                )
            };
            anyhow::ensure!(
                result == kCVReturnSuccess,
                "could not create texture cache, code: {result}"
            );
            unsafe { Ok(CVMetalTextureCache::wrap_under_create_rule(this)) }
        }

        /// # Safety
        ///
        /// The arguments to this function must be valid according to CVMetalTextureCacheCreateTextureFromImage
        pub unsafe fn create_texture_from_image(
            &self,
            source: ::core_video::image_buffer::CVImageBufferRef,
            texture_attributes: CFDictionaryRef,
            pixel_format: MTLPixelFormat,
            width: usize,
            height: usize,
            plane_index: usize,
        ) -> Result<CVMetalTexture> {
            let mut this = ptr::null();
            let result = unsafe {
                CVMetalTextureCacheCreateTextureFromImage(
                    kCFAllocatorDefault,
                    self.as_concrete_TypeRef(),
                    source,
                    texture_attributes,
                    pixel_format,
                    width,
                    height,
                    plane_index,
                    &mut this,
                )
            };
            anyhow::ensure!(
                result == kCVReturnSuccess,
                "could not create texture, code: {result}"
            );
            unsafe { Ok(CVMetalTexture::wrap_under_create_rule(this)) }
        }
    }

    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {
        fn CVMetalTextureCacheGetTypeID() -> CFTypeID;
        fn CVMetalTextureCacheCreate(
            allocator: CFAllocatorRef,
            cache_attributes: CFDictionaryRef,
            metal_device: *const MTLDevice,
            texture_attributes: CFDictionaryRef,
            cache_out: *mut CVMetalTextureCacheRef,
        ) -> CVReturn;
        fn CVMetalTextureCacheCreateTextureFromImage(
            allocator: CFAllocatorRef,
            texture_cache: CVMetalTextureCacheRef,
            source_image: ::core_video::image_buffer::CVImageBufferRef,
            texture_attributes: CFDictionaryRef,
            pixel_format: MTLPixelFormat,
            width: usize,
            height: usize,
            plane_index: usize,
            texture_out: *mut CVMetalTextureRef,
        ) -> CVReturn;
    }

    #[repr(C)]
    pub struct __CVMetalTexture(c_void);
    pub type CVMetalTextureRef = *const __CVMetalTexture;

    declare_TCFType!(CVMetalTexture, CVMetalTextureRef);
    impl_TCFType!(CVMetalTexture, CVMetalTextureRef, CVMetalTextureGetTypeID);
    impl_CFTypeDescription!(CVMetalTexture);

    impl CVMetalTexture {
        pub fn as_texture_ref(&self) -> &metal::TextureRef {
            unsafe {
                let texture = CVMetalTextureGetTexture(self.as_concrete_TypeRef());
                metal::TextureRef::from_ptr(texture as *mut _)
            }
        }
    }

    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {
        fn CVMetalTextureGetTypeID() -> CFTypeID;
        fn CVMetalTextureGetTexture(texture: CVMetalTextureRef) -> *mut c_void;
    }
}

#[cfg(target_os = "macos")]
pub mod video_toolbox {
    #![allow(non_snake_case)]

    use crate::bindings::{
        CMSampleTimingInfo, CMTime, CMTimeMake, CMVideoCodecType, kCMTimeInvalid,
        kCMVideoCodecType_H264,
    };
    use crate::core_media::{CMBlockBuffer, CMBlockBufferRef, CMFormatDescription, CMFormatDescriptionRef, CMSampleBuffer, CMSampleBufferRef};
    use anyhow::{Context, Result};
    use core_foundation::{
        base::{kCFAllocatorDefault, Boolean, CFTypeID, OSStatus, TCFType},
        declare_TCFType,
        dictionary::{CFDictionary, CFDictionaryRef},
        impl_CFTypeDescription, impl_TCFType,
        mach_port::CFAllocatorRef,
        number::CFNumber,
        string::CFString,
    };
    use core_video::pixel_buffer::CVPixelBuffer;
    use std::{
        ffi::c_void,
        ptr,
        sync::{Arc, Mutex},
    };

    pub const NAL_UNIT_HEADER_LENGTH: i32 = 4;
    pub const HEVC_NAL_UNIT_HEADER_LENGTH: i32 = 4;

    pub const CODEC_TYPE_H264: CMVideoCodecType = kCMVideoCodecType_H264;
    pub const CODEC_TYPE_HEVC: CMVideoCodecType = 0x68766331; // 'hvc1'

    #[repr(C)]
    pub struct __VTDecompressionSession(c_void);
    pub type VTDecompressionSessionRef = *mut __VTDecompressionSession;

    declare_TCFType!(VTDecompressionSession, VTDecompressionSessionRef);
    impl_TCFType!(
        VTDecompressionSession,
        VTDecompressionSessionRef,
        VTDecompressionSessionGetTypeID
    );
    impl_CFTypeDescription!(VTDecompressionSession);

    #[repr(C)]
    struct VTDecompressionOutputCallbackRecord {
        decompression_output_callback: DecompressionOutputCallback,
        decompression_output_ref_con: *mut c_void,
    }

    type DecompressionOutputCallback = unsafe extern "C" fn(
        decompression_output_ref_con: *mut c_void,
        source_frame_ref_con: *mut c_void,
        status: OSStatus,
        info_flags: u32,
        image_buffer: ::core_video::image_buffer::CVImageBufferRef,
        presentation_time_stamp: CMTime,
        presentation_duration: CMTime,
    );

    struct CallbackContext {
        sender: std::sync::mpsc::Sender<DecodedFrame>,
    }

    pub struct DecodedFrame {
        pub pixel_buffer: CVPixelBuffer,
        pub presentation_time: CMTime,
        pub duration: CMTime,
    }

    unsafe impl Send for DecodedFrame {}

    unsafe extern "C" fn decompression_output_callback(
        decompression_output_ref_con: *mut c_void,
        _source_frame_ref_con: *mut c_void,
        status: OSStatus,
        _info_flags: u32,
        image_buffer: ::core_video::image_buffer::CVImageBufferRef,
        presentation_time_stamp: CMTime,
        presentation_duration: CMTime,
    ) {
        if status != 0 {
            log::error!("VTDecompressionSession decode error: {status}");
            return;
        }

        if image_buffer.is_null() {
            return;
        }

        let context = &*(decompression_output_ref_con as *const CallbackContext);
        let pixel_buffer = CVPixelBuffer::wrap_under_get_rule(image_buffer);

        let frame = DecodedFrame {
            pixel_buffer,
            presentation_time: presentation_time_stamp,
            duration: presentation_duration,
        };

        if let Err(error) = context.sender.send(frame) {
            log::warn!("Failed to send decoded frame: {error}");
        }
    }

    pub struct VideoDecoder {
        session: VTDecompressionSession,
        format_description: CMFormatDescription,
        _callback_context: Box<CallbackContext>,
        frame_receiver: std::sync::mpsc::Receiver<DecodedFrame>,
        codec_type: CMVideoCodecType,
    }

    impl VideoDecoder {
        pub fn new_h264(sps: &[u8], pps: &[u8]) -> Result<Self> {
            let format_description = create_h264_format_description(sps, pps)?;
            Self::with_format_description(format_description, CODEC_TYPE_H264)
        }

        pub fn new_hevc(vps: &[u8], sps: &[u8], pps: &[u8]) -> Result<Self> {
            let format_description = create_hevc_format_description(vps, sps, pps)?;
            Self::with_format_description(format_description, CODEC_TYPE_HEVC)
        }

        fn with_format_description(
            format_description: CMFormatDescription,
            codec_type: CMVideoCodecType,
        ) -> Result<Self> {
            let (sender, receiver) = std::sync::mpsc::channel();

            let callback_context = Box::new(CallbackContext { sender });
            let callback_context_ptr = &*callback_context as *const CallbackContext as *mut c_void;

            let callback_record = VTDecompressionOutputCallbackRecord {
                decompression_output_callback: decompression_output_callback,
                decompression_output_ref_con: callback_context_ptr,
            };

            let destination_attributes = create_destination_pixel_buffer_attributes()?;

            let mut session: VTDecompressionSessionRef = ptr::null_mut();
            let status = unsafe {
                VTDecompressionSessionCreate(
                    kCFAllocatorDefault,
                    format_description.as_concrete_TypeRef(),
                    ptr::null(),
                    destination_attributes.as_concrete_TypeRef(),
                    &callback_record,
                    &mut session,
                )
            };

            anyhow::ensure!(
                status == 0,
                "VTDecompressionSessionCreate failed with status: {status}"
            );
            anyhow::ensure!(!session.is_null(), "VTDecompressionSession is null");

            let session = unsafe { VTDecompressionSession::wrap_under_create_rule(session) };

            Ok(Self {
                session,
                format_description,
                _callback_context: callback_context,
                frame_receiver: receiver,
                codec_type,
            })
        }

        pub fn decode_frame(&self, nal_data: &[u8], pts: CMTime, dts: CMTime, is_keyframe: bool) -> Result<()> {
            let owned_sample = create_sample_buffer(
                &self.format_description,
                nal_data,
                pts,
                dts,
                is_keyframe,
            )?;

            let decode_flags = if is_keyframe {
                0
            } else {
                1 // kVTDecodeFrame_EnableAsynchronousDecompression
            };

            let status = unsafe {
                VTDecompressionSessionDecodeFrame(
                    self.session.as_concrete_TypeRef(),
                    owned_sample.sample_buffer.as_concrete_TypeRef(),
                    decode_flags,
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };

            anyhow::ensure!(
                status == 0,
                "VTDecompressionSessionDecodeFrame failed with status: {status}"
            );

            Ok(())
        }

        pub fn try_receive_frame(&self) -> Option<DecodedFrame> {
            self.frame_receiver.try_recv().ok()
        }

        pub fn receive_frame(&self) -> Result<DecodedFrame> {
            self.frame_receiver
                .recv()
                .context("Failed to receive decoded frame")
        }

        pub fn receive_frame_timeout(&self, timeout: std::time::Duration) -> Option<DecodedFrame> {
            self.frame_receiver.recv_timeout(timeout).ok()
        }

        pub fn flush(&self) -> Result<()> {
            let status = unsafe {
                VTDecompressionSessionWaitForAsynchronousFrames(self.session.as_concrete_TypeRef())
            };
            anyhow::ensure!(
                status == 0,
                "VTDecompressionSessionWaitForAsynchronousFrames failed: {status}"
            );
            Ok(())
        }

        pub fn codec_type(&self) -> CMVideoCodecType {
            self.codec_type
        }
    }

    impl Drop for VideoDecoder {
        fn drop(&mut self) {
            unsafe {
                VTDecompressionSessionInvalidate(self.session.as_concrete_TypeRef());
            }
        }
    }

    fn create_h264_format_description(sps: &[u8], pps: &[u8]) -> Result<CMFormatDescription> {
        let parameter_sets = [sps.as_ptr(), pps.as_ptr()];
        let parameter_set_sizes = [sps.len(), pps.len()];

        let mut format_description: CMFormatDescriptionRef = ptr::null();
        let status = unsafe {
            CMVideoFormatDescriptionCreateFromH264ParameterSets(
                kCFAllocatorDefault,
                2,
                parameter_sets.as_ptr(),
                parameter_set_sizes.as_ptr(),
                NAL_UNIT_HEADER_LENGTH,
                &mut format_description,
            )
        };

        anyhow::ensure!(
            status == 0,
            "CMVideoFormatDescriptionCreateFromH264ParameterSets failed: {status}"
        );
        anyhow::ensure!(
            !format_description.is_null(),
            "CMFormatDescription is null"
        );

        Ok(unsafe { CMFormatDescription::wrap_under_create_rule(format_description) })
    }

    fn create_hevc_format_description(vps: &[u8], sps: &[u8], pps: &[u8]) -> Result<CMFormatDescription> {
        let parameter_sets = [vps.as_ptr(), sps.as_ptr(), pps.as_ptr()];
        let parameter_set_sizes = [vps.len(), sps.len(), pps.len()];

        let mut format_description: CMFormatDescriptionRef = ptr::null();
        let status = unsafe {
            CMVideoFormatDescriptionCreateFromHEVCParameterSets(
                kCFAllocatorDefault,
                3,
                parameter_sets.as_ptr(),
                parameter_set_sizes.as_ptr(),
                HEVC_NAL_UNIT_HEADER_LENGTH,
                ptr::null(),
                &mut format_description,
            )
        };

        anyhow::ensure!(
            status == 0,
            "CMVideoFormatDescriptionCreateFromHEVCParameterSets failed: {status}"
        );
        anyhow::ensure!(
            !format_description.is_null(),
            "CMFormatDescription is null"
        );

        Ok(unsafe { CMFormatDescription::wrap_under_create_rule(format_description) })
    }

    fn create_destination_pixel_buffer_attributes() -> Result<CFDictionary<CFString, CFNumber>> {
        use crate::core_video::kCVPixelFormatType_420YpCbCr8BiPlanarFullRange;

        let pixel_format_key = unsafe {
            CFString::wrap_under_get_rule(kCVPixelBufferPixelFormatTypeKey)
        };
        let pixel_format_value = CFNumber::from(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange as i64);

        let io_surface_key = unsafe {
            CFString::wrap_under_get_rule(kCVPixelBufferIOSurfacePropertiesKey)
        };

        let metal_compat_key = unsafe {
            CFString::wrap_under_get_rule(kCVPixelBufferMetalCompatibilityKey)
        };
        let metal_compat_value = CFNumber::from(1i32);

        Ok(CFDictionary::from_CFType_pairs(&[
            (pixel_format_key, pixel_format_value),
            (metal_compat_key, metal_compat_value),
        ]))
    }

    fn create_sample_buffer(
        format_description: &CMFormatDescription,
        nal_data: &[u8],
        pts: CMTime,
        dts: CMTime,
        _is_keyframe: bool,
    ) -> Result<OwnedSampleBuffer> {
        let owned_block = create_block_buffer(nal_data)?;

        let timing_info = CMSampleTimingInfo {
            duration: kCMTimeInvalid,
            presentationTimeStamp: pts,
            decodeTimeStamp: dts,
        };

        let mut sample_buffer: CMSampleBufferRef = ptr::null();
        let sample_size = nal_data.len();
        let status = unsafe {
            CMSampleBufferCreateReady(
                kCFAllocatorDefault,
                owned_block.block_buffer.as_concrete_TypeRef(),
                format_description.as_concrete_TypeRef(),
                1,
                1,
                &timing_info,
                1,
                &sample_size,
                &mut sample_buffer,
            )
        };

        anyhow::ensure!(status == 0, "CMSampleBufferCreateReady failed: {status}");
        anyhow::ensure!(!sample_buffer.is_null(), "CMSampleBuffer is null");

        Ok(OwnedSampleBuffer {
            sample_buffer: unsafe { CMSampleBuffer::wrap_under_create_rule(sample_buffer) },
            _block_buffer: owned_block,
        })
    }

    struct OwnedSampleBuffer {
        sample_buffer: CMSampleBuffer,
        _block_buffer: OwnedBlockBuffer,
    }

    fn create_block_buffer(data: &[u8]) -> Result<OwnedBlockBuffer> {
        let mut block_buffer: CMBlockBufferRef = ptr::null();

        let owned_data = data.to_vec().into_boxed_slice();
        let data_ptr = owned_data.as_ptr() as *mut c_void;
        let data_len = owned_data.len();

        let status = unsafe {
            CMBlockBufferCreateWithMemoryBlock(
                kCFAllocatorDefault,
                data_ptr,
                data_len,
                kCFAllocatorNull,
                ptr::null(),
                0,
                data_len,
                0,
                &mut block_buffer,
            )
        };

        anyhow::ensure!(
            status == 0,
            "CMBlockBufferCreateWithMemoryBlock failed: {status}"
        );
        anyhow::ensure!(!block_buffer.is_null(), "CMBlockBuffer is null");

        Ok(OwnedBlockBuffer {
            block_buffer: unsafe { CMBlockBuffer::wrap_under_get_rule(block_buffer) },
            _data: owned_data,
        })
    }

    struct OwnedBlockBuffer {
        block_buffer: CMBlockBuffer,
        _data: Box<[u8]>,
    }

    #[link(name = "VideoToolbox", kind = "framework")]
    unsafe extern "C" {
        fn VTDecompressionSessionGetTypeID() -> CFTypeID;
        fn VTDecompressionSessionCreate(
            allocator: CFAllocatorRef,
            video_format_description: CMFormatDescriptionRef,
            video_decoder_specification: CFDictionaryRef,
            destination_image_buffer_attributes: CFDictionaryRef,
            output_callback: *const VTDecompressionOutputCallbackRecord,
            decompression_session_out: *mut VTDecompressionSessionRef,
        ) -> OSStatus;
        fn VTDecompressionSessionDecodeFrame(
            session: VTDecompressionSessionRef,
            sample_buffer: CMSampleBufferRef,
            decode_flags: u32,
            source_frame_ref_con: *mut c_void,
            info_flags_out: *mut u32,
        ) -> OSStatus;
        fn VTDecompressionSessionInvalidate(session: VTDecompressionSessionRef);
        fn VTDecompressionSessionWaitForAsynchronousFrames(
            session: VTDecompressionSessionRef,
        ) -> OSStatus;
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMVideoFormatDescriptionCreateFromH264ParameterSets(
            allocator: CFAllocatorRef,
            parameter_set_count: usize,
            parameter_set_pointers: *const *const u8,
            parameter_set_sizes: *const usize,
            nal_unit_header_length: i32,
            format_description_out: *mut CMFormatDescriptionRef,
        ) -> OSStatus;
        fn CMVideoFormatDescriptionCreateFromHEVCParameterSets(
            allocator: CFAllocatorRef,
            parameter_set_count: usize,
            parameter_set_pointers: *const *const u8,
            parameter_set_sizes: *const usize,
            nal_unit_header_length: i32,
            extensions: CFDictionaryRef,
            format_description_out: *mut CMFormatDescriptionRef,
        ) -> OSStatus;
        fn CMBlockBufferCreateWithMemoryBlock(
            structure_allocator: CFAllocatorRef,
            memory_block: *mut c_void,
            block_length: usize,
            block_allocator: CFAllocatorRef,
            custom_block_source: *const c_void,
            offset_to_data: usize,
            data_length: usize,
            flags: u32,
            block_buffer_out: *mut CMBlockBufferRef,
        ) -> OSStatus;
        fn CMSampleBufferCreateReady(
            allocator: CFAllocatorRef,
            data_buffer: CMBlockBufferRef,
            format_description: CMFormatDescriptionRef,
            num_samples: i32,
            num_sample_timing_entries: i32,
            sample_timing_array: *const CMSampleTimingInfo,
            num_sample_size_entries: i32,
            sample_size_array: *const usize,
            sample_buffer_out: *mut CMSampleBufferRef,
        ) -> OSStatus;
    }

    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {
        static kCVPixelBufferPixelFormatTypeKey: core_foundation::string::CFStringRef;
        static kCVPixelBufferIOSurfacePropertiesKey: core_foundation::string::CFStringRef;
        static kCVPixelBufferMetalCompatibilityKey: core_foundation::string::CFStringRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFAllocatorNull: CFAllocatorRef;
    }

    pub fn make_time(value: i64, timescale: i32) -> CMTime {
        unsafe { CMTimeMake(value, timescale) }
    }

    pub fn time_get_seconds(time: CMTime) -> f64 {
        unsafe { CMTimeGetSeconds(time) }
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {
        fn CMTimeGetSeconds(time: CMTime) -> f64;
    }
}
