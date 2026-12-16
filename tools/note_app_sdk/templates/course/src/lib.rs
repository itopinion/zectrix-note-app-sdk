#![no_std]

#[macro_use]
mod support;
mod course;

sample!(course::Course, course::Course::INITIAL);
