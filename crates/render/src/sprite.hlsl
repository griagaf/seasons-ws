Texture2DArray<float> atlas : register(t0);
SamplerState atlas_sampler : register(s0);

struct Vertex {
    float4 position : SV_Position;
    float2 uv : TEXCOORD;
    float opacity : OPACITY;
    float2 profile : PROFILE;
};

Vertex vertex_main(uint vertex_id : SV_VertexID, float4 bounds : BOUNDS,
                   float opacity : OPACITY, float2 profile : PROFILE)
{
    float2 corner = float2(vertex_id & 1, vertex_id >> 1);
    float2 offset = (corner * 2.0 - 1.0) * bounds.zw * float2(1.0, -1.0);
    Vertex output;
    output.position = float4(bounds.xy + offset, 0.0, 1.0);
    output.uv = corner;
    if (opacity < 0.0)
        output.uv.y = 1.0 - corner.y;
    output.opacity = abs(opacity);
    output.profile = profile;
    return output;
}

float4 pixel_main(Vertex input) : SV_Target
{
    if (input.profile.x >= 0.0)
    {
        float height = lerp(input.profile.x, input.profile.y, input.uv.x);
        float elevation = (1.0 - input.uv.y) * max(input.profile.x, input.profile.y);
        float depth = height - elevation;
        float coverage = smoothstep(0.0, 1.4, depth);
        float3 tint = lerp(float3(0.78, 0.88, 0.98), float3(1, 1, 1), exp(-depth * 0.24));
        return float4(tint, 1.0) * (input.opacity * coverage);
    }
    float alpha = atlas.Sample(atlas_sampler, float3(input.uv, 0)) * input.opacity;
    return float4(alpha, alpha, alpha, alpha);
}
