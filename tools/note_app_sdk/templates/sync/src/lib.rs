#![no_std]

#[macro_use]
mod support;
mod sync;

sample!(sync::SyncApp, sync::SyncApp::INITIAL);
