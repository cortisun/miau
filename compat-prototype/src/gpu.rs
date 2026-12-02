use std::{
    error::Error,
    slice, thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::Graphics::{
        Direct3D::{D3D_FEATURE_LEVEL_11_0, Fxc::D3DCompile, ID3DBlob},
        Direct3D12::*,
        Dxgi::*,
    },
    core::{Interface, PCSTR, s},
};

fn blob_bytes(blob: &ID3DBlob) -> &[u8] {
    // The borrow keeps the COM blob alive for the entire slice lifetime.
    unsafe { slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let source = b"[numthreads(1,1,1)] void main() {}";
    let mut shader = None;
    let mut diagnostics = None;
    // The pointers and descriptors remain live until each Windows API call returns.
    unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None,
            s!("main"),
            s!("cs_5_0"),
            0,
            0,
            &mut shader,
            Some(&mut diagnostics),
        )
        .map_err(|error| {
            diagnostics.as_ref().map_or_else(
                || error.to_string(),
                |blob| String::from_utf8_lossy(blob_bytes(blob)).into_owned(),
            )
        })?;
        let shader = shader.ok_or("O compilador não retornou um shader")?;
        let mut device = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_11_0, &mut device)?;
        let device: ID3D12Device = device.ok_or("O D3D12 não retornou um dispositivo")?;
        let factory: IDXGIFactory4 = CreateDXGIFactory1()?;
        let adapter: IDXGIAdapter3 = factory.EnumAdapterByLuid(device.GetAdapterLuid())?;
        let adapter_desc = adapter.GetDesc2()?;
        let name = String::from_utf16_lossy(&adapter_desc.Description);
        println!("gpu={}", name.trim_end_matches('\0'));

        let mut root_blob = None;
        D3D12SerializeRootSignature(
            &D3D12_ROOT_SIGNATURE_DESC::default(),
            D3D_ROOT_SIGNATURE_VERSION_1,
            &mut root_blob,
            None,
        )?;
        let root_blob = root_blob.ok_or("A assinatura raiz não foi serializada")?;
        let root: ID3D12RootSignature = device.CreateRootSignature(0, blob_bytes(&root_blob))?;
        let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(root.clone())),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: shader.GetBufferPointer(),
                BytecodeLength: shader.GetBufferSize(),
            },
            ..Default::default()
        };
        let pipeline = device.CreateComputePipelineState::<ID3D12PipelineState>(&desc);
        std::mem::ManuallyDrop::drop(&mut desc.pRootSignature);
        let pipeline = pipeline?;
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_COMPUTE,
            ..Default::default()
        })?;
        let allocator: ID3D12CommandAllocator =
            device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COMPUTE)?;
        let commands: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COMPUTE, &allocator, &pipeline)?;
        commands.SetComputeRootSignature(&root);
        commands.Dispatch(1, 1, 1);
        commands.Close()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        queue.ExecuteCommandLists(&[Some(commands.cast()?)]);
        queue.Signal(&fence, 1)?;
        let started = Instant::now();
        while fence.GetCompletedValue() == 0 {
            if started.elapsed() > Duration::from_secs(5) {
                return Err("A GPU não confirmou o comando dentro de cinco segundos".into());
            }
            thread::sleep(Duration::from_millis(1));
        }
        device.GetDeviceRemovedReason()?;
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)?;
        println!(
            "pipeline=ok dispatch=ok memoria_local_bytes={} orcamento_local_bytes={}",
            info.CurrentUsage, info.Budget
        );
    }
    Ok(())
}
