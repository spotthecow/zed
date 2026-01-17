//! NAL unit parsing and format conversion utilities.
//!
//! This module handles conversion between:
//! - Annex-B format (start codes: 0x00 0x00 0x01 or 0x00 0x00 0x00 0x01)
//! - AVCC/HVCC format (length-prefixed NAL units)
//!
//! VideoToolbox expects AVCC/HVCC format, while HLS/MPEG-TS typically uses Annex-B.

use anyhow::{Context, Result};

pub const NAL_UNIT_LENGTH_SIZE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum H264NalUnitType {
    NonIdrSlice = 1,
    IdrSlice = 5,
    Sei = 6,
    Sps = 7,
    Pps = 8,
    AccessUnitDelimiter = 9,
    Other(u8),
}

impl From<u8> for H264NalUnitType {
    fn from(value: u8) -> Self {
        match value & 0x1F {
            1 => Self::NonIdrSlice,
            5 => Self::IdrSlice,
            6 => Self::Sei,
            7 => Self::Sps,
            8 => Self::Pps,
            9 => Self::AccessUnitDelimiter,
            other => Self::Other(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HevcNalUnitType {
    TrailN = 0,
    TrailR = 1,
    IdrWRadl = 19,
    IdrNLp = 20,
    CraNut = 21,
    VpsNut = 32,
    SpsNut = 33,
    PpsNut = 34,
    AudNut = 35,
    PrefixSeiNut = 39,
    SuffixSeiNut = 40,
    Other(u8),
}

impl From<u8> for HevcNalUnitType {
    fn from(value: u8) -> Self {
        let nal_type = (value >> 1) & 0x3F;
        match nal_type {
            0 => Self::TrailN,
            1 => Self::TrailR,
            19 => Self::IdrWRadl,
            20 => Self::IdrNLp,
            21 => Self::CraNut,
            32 => Self::VpsNut,
            33 => Self::SpsNut,
            34 => Self::PpsNut,
            35 => Self::AudNut,
            39 => Self::PrefixSeiNut,
            40 => Self::SuffixSeiNut,
            other => Self::Other(other),
        }
    }
}

pub struct NalUnit<'a> {
    pub data: &'a [u8],
}

impl<'a> NalUnit<'a> {
    pub fn h264_type(&self) -> Option<H264NalUnitType> {
        self.data.first().map(|&b| H264NalUnitType::from(b))
    }

    pub fn hevc_type(&self) -> Option<HevcNalUnitType> {
        self.data.first().map(|&b| HevcNalUnitType::from(b))
    }
}

pub struct AnnexBIterator<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> AnnexBIterator<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    fn find_start_code(&self, start: usize) -> Option<(usize, usize)> {
        let data = &self.data[start..];
        let mut i = 0;

        while i + 2 < data.len() {
            if data[i] == 0 && data[i + 1] == 0 {
                if data[i + 2] == 1 {
                    return Some((start + i, 3));
                } else if i + 3 < data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                    return Some((start + i, 4));
                }
            }
            i += 1;
        }

        None
    }
}

impl<'a> Iterator for AnnexBIterator<'a> {
    type Item = NalUnit<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let (start_pos, start_code_len) = self.find_start_code(self.position)?;

        let nal_start = start_pos + start_code_len;

        let nal_end = self
            .find_start_code(nal_start)
            .map(|(pos, _)| pos)
            .unwrap_or(self.data.len());

        self.position = nal_end;

        if nal_start < nal_end {
            Some(NalUnit {
                data: &self.data[nal_start..nal_end],
            })
        } else {
            None
        }
    }
}

pub fn annex_b_to_avcc(annex_b_data: &[u8]) -> Result<Vec<u8>> {
    let mut output = Vec::with_capacity(annex_b_data.len());

    for nal in AnnexBIterator::new(annex_b_data) {
        let length = nal.data.len() as u32;
        output.extend_from_slice(&length.to_be_bytes());
        output.extend_from_slice(nal.data);
    }

    Ok(output)
}

pub fn extract_h264_parameter_sets(annex_b_data: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut sps = None;
    let mut pps = None;

    for nal in AnnexBIterator::new(annex_b_data) {
        match nal.h264_type() {
            Some(H264NalUnitType::Sps) => sps = Some(nal.data.to_vec()),
            Some(H264NalUnitType::Pps) => pps = Some(nal.data.to_vec()),
            _ => {}
        }

        if sps.is_some() && pps.is_some() {
            break;
        }
    }

    let sps = sps.context("SPS not found in stream")?;
    let pps = pps.context("PPS not found in stream")?;

    Ok((sps, pps))
}

pub fn extract_hevc_parameter_sets(annex_b_data: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let mut vps = None;
    let mut sps = None;
    let mut pps = None;

    for nal in AnnexBIterator::new(annex_b_data) {
        match nal.hevc_type() {
            Some(HevcNalUnitType::VpsNut) => vps = Some(nal.data.to_vec()),
            Some(HevcNalUnitType::SpsNut) => sps = Some(nal.data.to_vec()),
            Some(HevcNalUnitType::PpsNut) => pps = Some(nal.data.to_vec()),
            _ => {}
        }

        if vps.is_some() && sps.is_some() && pps.is_some() {
            break;
        }
    }

    let vps = vps.context("VPS not found in stream")?;
    let sps = sps.context("SPS not found in stream")?;
    let pps = pps.context("PPS not found in stream")?;

    Ok((vps, sps, pps))
}

pub fn is_h264_keyframe(annex_b_data: &[u8]) -> bool {
    for nal in AnnexBIterator::new(annex_b_data) {
        if let Some(H264NalUnitType::IdrSlice) = nal.h264_type() {
            return true;
        }
    }
    false
}

pub fn is_hevc_keyframe(annex_b_data: &[u8]) -> bool {
    for nal in AnnexBIterator::new(annex_b_data) {
        match nal.hevc_type() {
            Some(HevcNalUnitType::IdrWRadl) | Some(HevcNalUnitType::IdrNLp) => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_annex_b_iterator() {
        let data = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1E, // SPS with 4-byte start code
            0x00, 0x00, 0x01, 0x68, 0xCE, 0x38, 0x80, // PPS with 3-byte start code
        ];

        let nals: Vec<_> = AnnexBIterator::new(&data).collect();
        assert_eq!(nals.len(), 2);
        assert_eq!(nals[0].data, &[0x67, 0x42, 0x00, 0x1E]);
        assert_eq!(nals[1].data, &[0x68, 0xCE, 0x38, 0x80]);
    }

    #[test]
    fn test_annex_b_to_avcc() {
        let annex_b = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, // NAL 1
            0x00, 0x00, 0x01, 0x68, 0xCE, // NAL 2
        ];

        let avcc = annex_b_to_avcc(&annex_b).unwrap();

        assert_eq!(
            avcc,
            &[
                0x00, 0x00, 0x00, 0x02, 0x67, 0x42, // NAL 1 with length prefix
                0x00, 0x00, 0x00, 0x02, 0x68, 0xCE, // NAL 2 with length prefix
            ]
        );
    }
}
