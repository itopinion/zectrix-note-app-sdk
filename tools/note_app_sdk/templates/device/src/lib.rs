#![no_std]

#[macro_use]
mod support;
mod device;

sample!(device::DeviceTool, device::DeviceTool::INITIAL);
