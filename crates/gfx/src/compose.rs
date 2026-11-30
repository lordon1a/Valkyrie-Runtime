//! İki düzlem birleştirme (Series S, 30.11): konsolun ekran birleştiricisinin işi. Düzlem 0 (oyun,
//! 1920x1080) takas zincirinin 4K tamponuna ölçeklenerek çizilir, düzlem 1 (arayüz, 3840x2160)
//! üstüne önceden çarpılmış alfa ile harmanlanır: `ui.rgb + oyun.rgb * (1 - ui.a)`.
//! `VICTORY_COMPOSE=0` kapatır (yalnız son düzlem kopyalanır); `VICTORY_COMPOSE_STRAIGHT=1` düz alfa.

use std::ffi::c_void;
use std::sync::OnceLock;
use windows::core::{s, Interface};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

static COMPOSED: host::Counter = host::Counter::new("gfx: presents composed from two planes (game plane scaled under the UI plane)");

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("VICTORY_COMPOSE").as_deref() != Ok("0"))
}

const HLSL: &str = r#"
Texture2D g : register(t0); Texture2D u : register(t1); SamplerState s : register(s0);
cbuffer C : register(b0) { float4 guv; float4 uuv; float straight; };
struct V { float4 p : SV_Position; float2 t : TEXCOORD0; };
V vs(uint i : SV_VertexID) { V o; float2 t = float2((i << 1) & 2, i & 2); o.t = t; o.p = float4(t * float2(2, -2) + float2(-1, 1), 0, 1); return o; }
float4 ps(V i) : SV_Target {
    float4 a = g.Sample(s, i.t * guv.xy + guv.zw);
    float4 b = u.Sample(s, i.t * uuv.xy + uuv.zw);
    float3 c = straight > 0.5 ? lerp(a.rgb, b.rgb, b.a) : b.rgb + a.rgb * (1 - b.a);
    return float4(c, 1);
}
"#;

pub(crate) struct Compose {
    rs: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    srv: ID3D12DescriptorHeap,
    rtv: ID3D12DescriptorHeap,
    srv_step: u32,
    rtv_step: u32,
    format: DXGI_FORMAT,
}
unsafe impl Send for Compose {}

fn blob(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

fn compile(entry: windows::core::PCSTR, target: windows::core::PCSTR) -> windows::core::Result<ID3DBlob> {
    let mut code: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    let r = unsafe { D3DCompile(HLSL.as_ptr() as *const c_void, HLSL.len(), s!("compose"), None, None, entry, target, 0, 0, &mut code, Some(&mut err)) };
    if let Err(e) = r {
        if let Some(e) = err {
            host::log!("gfx: compose shader: {}", String::from_utf8_lossy(blob(&e)));
        }
        return Err(e);
    }
    Ok(code.unwrap())
}

impl Compose {
    pub(crate) fn new(dev: &ID3D12Device, format: DXGI_FORMAT, buffers: u32) -> windows::core::Result<Compose> {
        unsafe {
            let range = D3D12_DESCRIPTOR_RANGE { RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV, NumDescriptors: 2, BaseShaderRegister: 0, RegisterSpace: 0, OffsetInDescriptorsFromTableStart: 0 };
            let params = [
                D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &range } }, ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL },
                D3D12_ROOT_PARAMETER { ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS, Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 9 } }, ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL },
            ];
            let sampler = D3D12_STATIC_SAMPLER_DESC {
                Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                MaxLOD: f32::MAX, ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL, ..Default::default()
            };
            let d = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 2, pParameters: params.as_ptr(), NumStaticSamplers: 1, pStaticSamplers: &sampler, Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE };
            let mut b: Option<ID3DBlob> = None;
            D3D12SerializeRootSignature(&d, D3D_ROOT_SIGNATURE_VERSION_1, &mut b, None)?;
            let rs: ID3D12RootSignature = dev.CreateRootSignature(0, blob(b.as_ref().unwrap()))?;
            let (vs, ps) = (compile(s!("vs"), s!("vs_5_1"))?, compile(s!("ps"), s!("ps_5_1"))?);
            let mut desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&rs),
                VS: D3D12_SHADER_BYTECODE { pShaderBytecode: vs.GetBufferPointer(), BytecodeLength: vs.GetBufferSize() },
                PS: D3D12_SHADER_BYTECODE { pShaderBytecode: ps.GetBufferPointer(), BytecodeLength: ps.GetBufferSize() },
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_NONE, DepthClipEnable: true.into(), ..Default::default() },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            desc.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
            desc.RTVFormats[0] = format;
            let pso: ID3D12PipelineState = dev.CreateGraphicsPipelineState(&desc)?;
            let srv: ID3D12DescriptorHeap = dev.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, NumDescriptors: 2 * buffers, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, NodeMask: 0 })?;
            let rtv: ID3D12DescriptorHeap = dev.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: buffers, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, NodeMask: 0 })?;
            host::log!("gfx: compose pass made (target format {})", format.0);
            Ok(Compose {
                rs, pso, srv, rtv,
                srv_step: dev.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV),
                rtv_step: dev.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV),
                format,
            })
        }
    }

    pub(crate) fn format(&self) -> DXGI_FORMAT {
        self.format
    }

    /// Draws `game` (scaled) under `ui` into `back` (in the render-target state); both planes in
    /// the pixel-shader-resource state. `slot` picks this frame's descriptors.
    pub(crate) unsafe fn draw(&self, dev: &ID3D12Device, list: &ID3D12GraphicsCommandList, slot: usize, back: &ID3D12Resource, game: (&ID3D12Resource, RECT), ui: (&ID3D12Resource, RECT)) {
        unsafe {
            let srv_cpu = self.srv.GetCPUDescriptorHandleForHeapStart().ptr + slot * 2 * self.srv_step as usize;
            let srv_gpu = self.srv.GetGPUDescriptorHandleForHeapStart().ptr + (slot * 2 * self.srv_step as usize) as u64;
            let mut uv = [0f32; 9];
            for (i, (res, r)) in [game, ui].into_iter().enumerate() {
                let d = res.GetDesc();
                let v = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: d.Format,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                dev.CreateShaderResourceView(res, Some(&v), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_cpu + i * self.srv_step as usize });
                let (w, h) = (d.Width as f32, d.Height as f32);
                uv[i * 4..i * 4 + 4].copy_from_slice(&[(r.right - r.left) as f32 / w, (r.bottom - r.top) as f32 / h, r.left as f32 / w, r.top as f32 / h]);
            }
            uv[8] = if std::env::var("VICTORY_COMPOSE_STRAIGHT").as_deref() == Ok("1") { 1.0 } else { 0.0 };
            let rtv = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.rtv.GetCPUDescriptorHandleForHeapStart().ptr + slot * self.rtv_step as usize };
            dev.CreateRenderTargetView(back, None, rtv);
            let bd = back.GetDesc();
            list.SetDescriptorHeaps(&[Some(self.srv.clone())]);
            list.SetGraphicsRootSignature(&self.rs);
            list.SetPipelineState(&self.pso);
            list.SetGraphicsRootDescriptorTable(0, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: srv_gpu });
            list.SetGraphicsRoot32BitConstants(1, 9, uv.as_ptr() as *const c_void, 0);
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: bd.Width as f32, Height: bd.Height as f32, MinDepth: 0.0, MaxDepth: 1.0 }]);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: bd.Width as i32, bottom: bd.Height as i32 }]);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(3, 1, 0, 0);
            COMPOSED.hit();
        }
    }
}

#[allow(dead_code)]
fn _iface_check(x: &ID3D12Resource) -> windows::core::Result<ID3D12Resource> {
    x.cast()
}
