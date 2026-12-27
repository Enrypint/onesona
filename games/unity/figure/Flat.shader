// An avatar as pictures for a flat game. The first pass draws a limb much larger than it will be, and the second one makes pixels of it.
// The other two do the same for a picture that stands alone, in the light and with the lines of the pictures around it.
Shader "Sona/Flat"
{
    Properties
    {
        _MainTex ("Texture", 2D) = "white" {}
        _Color ("Colour", Color) = (1, 1, 1, 1)
        _Cutoff ("Holes where alpha is lower", Range(0, 1)) = 0
        _GlowTex ("Glow", 2D) = "white" {}
        _GlowColor ("Glow colour", Color) = (0, 0, 0, 0)
        _Times ("How many times larger, at most 8", Float) = 4
        _Soft ("Edges can be see-through", Float) = 0
        _Sky ("Light from everywhere", Vector) = (0.2, 0.2, 0.2, 0)
        _Lamp1 ("Where one lamp is", Vector) = (0, 1, 0, 0)
        _Lamp2 ("Where the other one is", Vector) = (0, 1, 0, 0)
        _Light1 ("Its light", Vector) = (0, 0, 0, 0)
        _Light2 ("Its light", Vector) = (0, 0, 0, 0)
        _Steps ("Steps of light, or 0 for smooth light", Float) = 0
        _Edge ("Width of the line around it", Float) = 0
        _Step ("How far a limb is in front to get a line", Float) = 0
        _Ink ("Colour of the lines", Vector) = (0, 0, 0, 0)
    }
    SubShader
    {
        Pass
        {
            Cull Off
            CGPROGRAM
            #pragma vertex Place
            #pragma fragment Paint
            #pragma target 3.0
            #include "UnityCG.cginc"

            // From above, a little from the front and towards whoever looks. Few steps of light look like drawn by hand.
            static const float3 Lamp = float3(0.352, 0.755, -0.553);
            static const float Middle = 0.62, Strength = 0.5, Darkest = 0.45, Brightest = 1.05, Steps = 5;

            sampler2D _MainTex, _GlowTex;
            float4 _Color, _GlowColor;
            float _Cutoff;

            struct Point
            {
                float4 position : SV_POSITION;
                float3 normal : NORMAL;
                float2 uv : TEXCOORD0;
            };

            Point Place(appdata_base corner)
            {
                Point result;
                result.position = UnityObjectToClipPos(corner.vertex);
                result.normal = UnityObjectToWorldNormal(corner.normal);
                result.uv = corner.texcoord;
                return result;
            }

            float4 Paint(Point here, float facing : VFACE) : SV_Target
            {
                float4 color = tex2D(_MainTex, here.uv) * _Color;
                clip(color.a - _Cutoff);
                float3 normal = normalize(here.normal) * (facing > 0 ? 1 : -1);
                float light = round(clamp(Middle + Strength * dot(normal, Lamp), Darkest, Brightest) * Steps) / Steps;
                return float4(color.rgb * light + tex2D(_GlowTex, here.uv).rgb * _GlowColor.rgb, 1);
            }
            ENDCG
        }

        Pass
        {
            Cull Off
            ZTest Always
            ZWrite Off
            CGPROGRAM
            #pragma vertex vert_img
            #pragma fragment Shrink
            #pragma target 3.0
            #include "UnityCG.cginc"

            sampler2D _MainTex;
            float4 _MainTex_TexelSize;
            float _Times, _Soft;

            float4 Shrink(v2f_img here) : SV_Target
            {
                float2 corner = floor(here.uv * _MainTex_TexelSize.zw / _Times) * _Times + 0.5;
                float4 sum = 0;
                [loop] for (int y = 0; y < (int)_Times; y++)
                {
                    [loop] for (int x = 0; x < (int)_Times; x++) sum += tex2Dlod(_MainTex, float4((corner + float2(x, y)) * _MainTex_TexelSize.xy, 0, 0));
                }
                float covered = sum.a / (_Times * _Times);
                if (_Soft < 0.5) covered = covered < 0.5 ? 0 : 1;
                return covered == 0 ? 0 : float4(sum.rgb / sum.a, covered);
            }
            ENDCG
        }

        Pass
        {
            Cull Off
            CGPROGRAM
            #pragma vertex Place
            #pragma fragment Paint
            #pragma target 3.0
            #include "UnityCG.cginc"

            sampler2D _MainTex, _GlowTex;
            float4 _Color, _GlowColor, _Sky, _Lamp1, _Lamp2, _Light1, _Light2;
            float _Cutoff, _Steps;

            struct Point
            {
                float4 position : SV_POSITION;
                float3 normal : NORMAL;
                float2 uv : TEXCOORD0;
            };

            Point Place(appdata_base corner)
            {
                Point result;
                result.position = UnityObjectToClipPos(corner.vertex);
                result.normal = mul((float3x3)UNITY_MATRIX_V, UnityObjectToWorldNormal(corner.normal));
                result.uv = corner.texcoord;
                return result;
            }

            float3 Lamp(float3 normal, float4 way, float4 light)
            {
                float hit = saturate(dot(normal, normalize(way.xyz)));
                return light.rgb * (_Steps > 0 ? saturate(ceil(hit * _Steps - 0.35) / _Steps) : hit);
            }

            // The alpha says how near this is, from 0.1 to 1, because lines go where a limb is in front of another.
            float4 Paint(Point here) : SV_Target
            {
                float4 color = tex2D(_MainTex, here.uv) * _Color;
                clip(color.a - _Cutoff);
                float3 normal = normalize(here.normal);
                normal *= normal.z < 0 ? -1 : 1;
                float3 light = _Sky.rgb + Lamp(normal, _Lamp1, _Light1) + Lamp(normal, _Lamp2, _Light2);
                #if defined(UNITY_REVERSED_Z)
                float near = here.position.z;
                #else
                float near = 1 - here.position.z;
                #endif
                return float4(color.rgb * light + tex2D(_GlowTex, here.uv).rgb * _GlowColor.rgb, 0.1 + 0.9 * near);
            }
            ENDCG
        }

        Pass
        {
            Cull Off
            ZTest Always
            ZWrite Off
            CGPROGRAM
            #pragma vertex vert_img
            #pragma fragment Shrink
            #pragma target 3.0
            #include "UnityCG.cginc"

            sampler2D _MainTex;
            float4 _MainTex_TexelSize, _Ink;
            float _Times, _Soft, _Edge, _Step;

            float4 Look(float2 place)
            {
                return any(place < 0 || place > _MainTex_TexelSize.zw) ? 0 : tex2Dlod(_MainTex, float4(place * _MainTex_TexelSize.xy, 0, 0));
            }

            // One texel of the large picture with the lines: around the avatar, and thinner where something is in front of this.
            float4 Drawn(float2 place)
            {
                float4 own = Look(place);
                if (_Edge <= 0) return float4(own.rgb, own.a > 0 ? 1 : 0);
                float around = 0, front = 0;
                [loop] for (int i = 0; i < 16; i++)
                {
                    float2 way;
                    sincos(i * UNITY_TWO_PI / 16, way.y, way.x);
                    around = max(around, max(Look(place + way * _Edge).a, Look(place + way * _Edge * 0.6).a));
                    front = max(front, max(Look(place + way * _Edge * 0.5).a, Look(place + way * _Edge * 0.25).a));
                }
                if (own.a <= 0) return around > 0 ? float4(_Ink.rgb, 1) : 0;
                return float4(front - own.a > _Step ? _Ink.rgb : own.rgb, 1);
            }

            float4 Shrink(v2f_img here) : SV_Target
            {
                float2 corner = floor(here.uv * _MainTex_TexelSize.zw / _Times) * _Times + 0.5;
                float4 sum = 0;
                [loop] for (int y = 0; y < (int)_Times; y++)
                {
                    [loop] for (int x = 0; x < (int)_Times; x++)
                    {
                        float4 one = Drawn(corner + float2(x, y));
                        sum += float4(one.rgb * one.a, one.a);
                    }
                }
                float covered = sum.a / (_Times * _Times);
                if (_Soft < 0.5) covered = covered < 0.5 ? 0 : 1;
                return covered == 0 ? 0 : float4(sum.rgb / sum.a, covered);
            }
            ENDCG
        }
    }
}
