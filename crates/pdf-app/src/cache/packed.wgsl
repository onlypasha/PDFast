// Resolve colors before filtering. A linear palette follows the index
// image. A block palette follows the directory in a 512-wide texture.
struct Params {
    rect: vec4<f32>,
    size: vec2<u32>,
    mode: u32,
    srgb: u32,
}
@group(0) @binding(0) var pixels: texture_2d<u32>;
@group(0) @binding(1) var<uniform> params: Params;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32((i<<1u)&2u)*2.0-1.0, f32(i&2u)*2.0-1.0, 0., 1.);
}
fn entry(offset: u32) -> u32 {
    let w=params.size.x;
    return textureLoad(pixels,vec2<u32>(offset%w,params.size.y+offset/w),0).r;
}
fn word(i: u32) -> u32 {
    return textureLoad(pixels, vec2<u32>(i & 511u, i >> 9u), 0).r;
}
fn read_pixel(coords: vec2<i32>) -> vec4<f32> {
    let p=clamp(coords,vec2<i32>(0),vec2<i32>(params.size)-1);
    if params.mode == 3u {
        let q = vec2<u32>(p);
        let grid = (params.size + 7u) / 8u;
        let block = word((q.y / 8u) * grid.x + q.x / 8u);
        var id = block & 32767u;
        if block < 32768u {
            id = word(block * 64u + (q.y % 8u) * 8u + q.x % 8u);
        }
        let color = grid.x * grid.y + id * 2u;
        return unpack4x8unorm(word(color) | (word(color + 1u) << 16u));
    }
    let v=textureLoad(pixels,p,0);
    if params.mode==0u {return vec4<f32>(vec3<f32>(f32(v.r)/255.),1.);}
    if params.mode==4u {return vec4<f32>(v)/255.;}
    if params.mode==1u {
        let n=v.r*4u;
        return vec4<f32>(vec3<f32>(vec3<u32>(entry(n),entry(n+1u),entry(n+2u)))/255.,1.);
    }
    return unpack4x8unorm(entry(v.r*2u) | (entry(v.r*2u+1u)<<16u));
}
@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv=(pos.xy-params.rect.xy)*params.rect.zw-0.5;
    let p=vec2<i32>(floor(uv));
    let f=fract(uv);
    // At native resolution many tiles are pixel aligned. Sample only the
    // contributing texel in that case, keeping bilinear zoom and previews.
    var c = read_pixel(p);
    if f.x > 0. {
        c = mix(c, read_pixel(p + vec2<i32>(1,0)), f.x);
    }
    if f.y > 0. {
        var b = read_pixel(p + vec2<i32>(0,1));
        if f.x > 0. {
            b = mix(b, read_pixel(p + vec2<i32>(1,1)), f.x);
        }
        c = mix(c, b, f.y);
    }
    if params.srgb!=0u {
        let linear=select(pow((c.rgb+0.055)/1.055,vec3<f32>(2.4)),c.rgb/12.92,c.rgb<=vec3<f32>(0.04045));
        return vec4<f32>(linear,c.a);
    }
    return c;
}
