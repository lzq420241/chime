use crate::{mlx_array, mlx_array_data_uint16, mlx_array_item_uint16};

#[repr(transparent)]
#[derive(Default, Clone, Copy)]
pub struct float16_t(pub u16);
pub type bfloat16_t = u16;

// MLX array::data<T>() and item<T>() expose storage bits without conversion.
pub unsafe fn mlx_array_data_float16(arr: mlx_array) -> *const float16_t {
    unsafe { mlx_array_data_uint16(arr).cast() }
}

pub unsafe fn mlx_array_data_bfloat16(arr: mlx_array) -> *const bfloat16_t {
    unsafe { mlx_array_data_uint16(arr) }
}

pub unsafe fn mlx_array_item_float16(res: *mut float16_t, arr: mlx_array) -> i32 {
    unsafe { mlx_array_item_uint16(res.cast(), arr) }
}

pub unsafe fn mlx_array_item_bfloat16(res: *mut bfloat16_t, arr: mlx_array) -> i32 {
    unsafe { mlx_array_item_uint16(res, arr) }
}
