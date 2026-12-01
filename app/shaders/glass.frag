// RommDeck's glass (design 05 §5.7): the top sheen, the rim highlight and
// the edge refraction, drawn over a panel's backdrop blur and tint.
// RommDeck's own.
//
// The panel is a rounded rectangle; a signed distance to its outline gives,
// for each pixel, how far inside the edge it is and which way the edge
// faces. Light comes from the top left:
// - the sheen is a soft light across the top that fades out linearly
//   (`uSheenHeight` down);
// - the rim is a thin line on the edge, brightest where it faces the light;
// - refraction: thick glass bends light at its edge, so a lens band inside
//   the edge shows a bright caustic on the lit side and a soft refracted
//   shadow on the far side, strongest at the edge and fading inwards.
// The backdrop itself is not displaced: this draws with a paint, which works
// the same on Skia and Impeller.
//
// A panel draws this twice: under its content with only the sheen (rim and
// shade transparent), and over it with only the rim and refraction (sheen
// transparent). The sheen is computed here rather than with a gradient
// paint so it depends on nothing but the panel's own size: Impeller's
// OpenGL ES renderer has been seen to stretch gradients wrongly, which drew
// the gradient's end as a hard light band across tall panels.
//
// Coordinates are the panel's local logical pixels (FlutterFragCoord).

#version 460 core

#include <flutter/runtime_effect.glsl>

uniform vec2 uSize;         // panel size
uniform float uRadius;      // corner radius
uniform float uRimWidth;    // rim width
uniform float uRefraction;  // 0-1: lens band width and strength
uniform vec4 uRim;          // rim colour, straight alpha
uniform vec4 uShade;        // refracted-shadow colour, straight alpha
uniform vec4 uSheen;        // sheen colour, straight alpha
uniform float uSheenHeight; // where the sheen has faded out

out vec4 fragColor;

float sdRoundBox(vec2 p, vec2 halfSize, float r) {
  vec2 q = abs(p) - halfSize + vec2(r);
  return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
}

void main() {
  vec2 local = FlutterFragCoord().xy;
  vec2 halfSize = uSize * 0.5;
  vec2 p = local - halfSize;
  float r = min(uRadius, min(halfSize.x, halfSize.y));
  float inside = -sdRoundBox(p, halfSize, r);
  if (inside < -1.0) {
    fragColor = vec4(0.0);
    return;
  }

  // The outward normal, from the distance field's gradient.
  float e = 0.5;
  vec2 n = vec2(
      sdRoundBox(p + vec2(e, 0.0), halfSize, r) - sdRoundBox(p - vec2(e, 0.0), halfSize, r),
      sdRoundBox(p + vec2(0.0, e), halfSize, r) - sdRoundBox(p - vec2(0.0, e), halfSize, r));
  float len = length(n);
  n = len > 0.0001 ? n / len : vec2(0.0, -1.0);
  float facing = dot(n, normalize(vec2(-0.55, -0.85)));

  // Rim, anti-aliased on both sides.
  float aa = 0.75;
  float edge = smoothstep(-aa, aa * 0.5, inside);
  float rim = edge * (1.0 - smoothstep(uRimWidth - aa, uRimWidth + aa, inside));
  rim *= 0.5 + 0.5 * max(facing, 0.0) + 0.2 * max(-facing, 0.0);

  // Edge refraction.
  float band = mix(6.0, 20.0, uRefraction);
  float t = clamp(inside / band, 0.0, 1.0);
  float lens = (1.0 - t) * (1.0 - t) * uRefraction;
  float caustic = lens * max(facing, 0.0);
  float shade = lens * max(-facing, 0.0);

  // The sheen, inside the outline only.
  float fade = clamp(local.y / max(uSheenHeight, 1.0), 0.0, 1.0);
  float sheen = edge * uSheen.a * (1.0 - fade);

  float hi = clamp(rim * uRim.a + caustic * uRim.a * 0.9, 0.0, 1.0);
  float lo = clamp(shade * uShade.a * 2.5, 0.0, 1.0) * (1.0 - hi);
  float sh = clamp(sheen, 0.0, 1.0) * (1.0 - hi - lo);
  // Premultiplied.
  fragColor = vec4(uRim.rgb * hi + uShade.rgb * lo + uSheen.rgb * sh, hi + lo + sh);
}
