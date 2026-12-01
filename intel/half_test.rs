//! Verify the Intel half-precision storage compatibility layer.
#![cfg(target_arch = "x86_64")]

use half::{bf16, f16};
use mlx_rs::{Array, Dtype, transforms::eval};

#[test]
fn intel_half_storage_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let values = [0.0_f32, -0.0, 1.5, -2.25, 0.00006103515625, 65504.0];
    let a = Array::from_slice(&values, &[6]);
    let fp16 = a.as_dtype(Dtype::Float16)?;
    let bf = a.as_dtype(Dtype::Bfloat16)?;
    eval([&fp16, &bf])?;
    let fp_expected: Vec<_> = values.iter().map(|v| f16::from_f32(*v).to_bits()).collect();
    let bf_expected: Vec<_> = values.iter().map(|v| bf16::from_f32(*v).to_bits()).collect();
    assert_eq!(fp16.as_slice::<f16>().iter().map(|v| v.to_bits()).collect::<Vec<_>>(), fp_expected);
    assert_eq!(bf.as_slice::<bf16>().iter().map(|v| v.to_bits()).collect::<Vec<_>>(), bf_expected);
    let scalar = Array::from_f32(1.5);
    assert_eq!(scalar.as_dtype(Dtype::Float16)?.item_exact::<f16>().to_bits(), f16::from_f32(1.5).to_bits());
    assert_eq!(scalar.as_dtype(Dtype::Bfloat16)?.item_exact::<bf16>().to_bits(), bf16::from_f32(1.5).to_bits());
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("half.safetensors");
    Array::save_safetensors([("fp16", &fp16), ("bf16", &bf)], None, &path)?;
    let loaded = Array::load_safetensors(&path)?;
    eval(loaded.values())?;
    assert_eq!(loaded["fp16"].as_slice::<f16>().iter().map(|v| v.to_bits()).collect::<Vec<_>>(), fp_expected);
    assert_eq!(loaded["bf16"].as_slice::<bf16>().iter().map(|v| v.to_bits()).collect::<Vec<_>>(), bf_expected);
    Ok(())
}
