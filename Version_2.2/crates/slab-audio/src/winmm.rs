#![allow(non_snake_case, non_camel_case_types)]

pub const WAVE_MAPPER: u32 = u32::MAX;
pub const WAVE_FORMAT_PCM: u16 = 1;
pub const WHDR_DONE: u32 = 0x0000_0001;

#[repr(C, packed)]
#[derive(Copy, Clone)]
pub struct WAVEFORMATEX {
    pub wFormatTag: u16,
    pub nChannels: u16,
    pub nSamplesPerSec: u32,
    pub nAvgBytesPerSec: u32,
    pub nBlockAlign: u16,
    pub wBitsPerSample: u16,
    pub cbSize: u16,
}

#[repr(C)]
pub struct WAVEHDR {
    pub lpData: *mut i16,
    pub dwBufferLength: u32,
    pub dwBytesRecorded: u32,
    pub dwUser: usize,
    pub dwFlags: u32,
    pub dwLoops: u32,
    pub lpNext: *mut WAVEHDR,
    pub reserved: usize,
}

#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    pub fn waveOutOpen(
        phwo: *mut isize,
        uDeviceID: u32,
        pwfx: *const WAVEFORMATEX,
        dwCallback: usize,
        dwInstance: usize,
        fdwOpen: u32,
    ) -> u32;
    pub fn waveOutPrepareHeader(hwo: isize, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    pub fn waveOutUnprepareHeader(hwo: isize, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    pub fn waveOutWrite(hwo: isize, pwh: *mut WAVEHDR, cbwh: u32) -> u32;
    pub fn waveOutReset(hwo: isize) -> u32;
    pub fn waveOutClose(hwo: isize) -> u32;
}
