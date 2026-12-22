Texture2D<float> atlas : register(t0);
SamplerState atlas_sampler : register(s0);

struct Vertex {
    float4 position : SV_Position;
    float2 uv : TEXCOORD;
    float opacity : OPACITY;
};

Vertex vertex_main(uint vertex_id : SV_VertexID, float4 bounds : BOUNDS, float opacity : OPACITY)
{
    float2 corner = float2(vertex_id & 1, vertex_id >> 1);
    float2 offset = (corner * 2.0 - 1.0) * bounds.zw * float2(1.0, -1.0);
    Vertex output;
    output.position = float4(bounds.xy + offset, 0.0, 1.0);
    output.uv = corner;
    output.opacity = opacity;
    return output;
}

float4 pixel_main(Vertex input) : SV_Target
{
    float alpha = atlas.Sample(atlas_sampler, input.uv) * input.opacity;
    return float4(alpha, alpha, alpha, alpha);
}
