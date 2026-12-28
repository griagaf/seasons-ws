Texture2DArray<float> atlas : register(t0);
SamplerState atlas_sampler : register(s0);

struct Vertex {
    float4 position : SV_Position;
    float2 uv : TEXCOORD;
    float opacity : OPACITY;
    float2 profile : PROFILE;
    nointerpolation float4 material : MATERIAL;
};

Vertex vertex_main(uint vertex_id : SV_VertexID, float4 bounds : BOUNDS,
                   float opacity : OPACITY, float2 shape : SHAPE, uint4 material : MATERIAL)
{
    float2 corner = float2(vertex_id & 1, vertex_id >> 1);
    float2 offset = (corner * 2.0 - 1.0) * bounds.zw * float2(1.0, -1.0);
    // A negative second component stores -height/width in place of crest heights.
    if (shape.y < 0.0 && shape.x != 0.0)
    {
        float sine, cosine;
        sincos(shape.x, sine, cosine);
        offset = cosine * offset + sine * float2(-shape.y * offset.y, offset.x / shape.y);
    }
    if (material.a == 4)
        offset *= 1.25; // Leave room for edge coverage on small snowballs.
    Vertex output;
    output.position = float4(bounds.xy + offset, 0.0, 1.0);
    output.uv = corner;
    if (opacity < 0.0)
        output.uv.y = 1.0 - corner.y;
    output.opacity = abs(opacity);
    output.profile = shape;
    output.material = float4(material.rgb / 255.0, material.a);
    return output;
}

float4 pixel_main(Vertex input) : SV_Target
{
    if (input.profile.y >= 0.0)
    {
        float height = lerp(input.profile.x, input.profile.y, input.uv.x);
        float elevation = (1.0 - input.uv.y) * max(input.profile.x, input.profile.y);
        float depth = height - elevation;
        float coverage = smoothstep(0.0, 1.4, depth);
        float3 tint = lerp(float3(0.70, 0.83, 0.96), float3(1, 1, 1), exp(-depth * 0.24));
        return float4(tint * input.material.rgb, 1.0) * (input.opacity * coverage);
    }
    float mask = atlas.Sample(atlas_sampler, float3(input.uv, input.material.a));
    float alpha = mask * input.opacity;
    float3 color = input.material.rgb;
    if (input.material.a == 4.0)
    {
        float2 p = (input.uv * 2.0 - 1.0) * 1.25;
        float halfWidth = clamp(1.55 * length(ddx(p)), 0.001, 0.5);
        alpha = smoothstep(0.5 - halfWidth, 0.5 + halfWidth, mask) * input.opacity;
        float sine, cosine;
        sincos(input.profile.x, sine, cosine);
        float2 normal = float2(cosine * p.x - sine * p.y, sine * p.x + cosine * p.y);
        float light = saturate(0.58 - dot(normal, float2(0.32, 0.55)) - 0.22 * dot(p,p));
        float grain = frac(52.982 * frac(dot(floor(input.uv * 36), float2(0.06711,0.00584))));
        color = lerp(float3(0.67, 0.80, 0.94), color, light) + 0.045 * grain;
    }
    return float4(saturate(color) * alpha, alpha);
}
