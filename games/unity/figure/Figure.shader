// An avatar in even light from the front. It depends on nothing that a game's renderer sets up, so it looks the same in all of them.
Shader "Sona/Figure"
{
    Properties
    {
        _MainTex ("Texture", 2D) = "white" {}
        _Color ("Colour", Color) = (1, 1, 1, 1)
        _Cutoff ("Holes where alpha is lower", Range(0, 1)) = 0
        _GlowTex ("Glow", 2D) = "white" {}
        _GlowColor ("Glow colour", Color) = (0, 0, 0, 0)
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

            static const float3 Lamp = float3(-0.235, 0.423, 0.875);
            static const float LampLight = 0.9, SkyLight = 0.45;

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
                float light = SkyLight + LampLight * saturate(dot(normal, Lamp));
                return float4(color.rgb * light + tex2D(_GlowTex, here.uv).rgb * _GlowColor.rgb, 1);
            }
            ENDCG
        }
    }
}
