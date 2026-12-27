/// A sign for the door. People should know before they are recognised.
pub const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 420" width="600" height="420" font-family="Overpass, Arial, sans-serif" fill="#fff">
<rect width="600" height="420" rx="34" fill="#00573f"/>
<rect x="12" y="12" width="576" height="396" rx="24" fill="none" stroke="#fff" stroke-width="7"/>
<g transform="translate(48 150) scale(.85)"><rect y="20" width="104" height="58" rx="10"/><path d="M104 40l34-18v54l-34-18z"/><rect x="22" y="78" width="12" height="34"/><rect x="4" y="106" width="48" height="12" rx="4"/><circle cx="30" cy="49" r="13" fill="#00573f"/></g>
<text x="188" y="100" font-size="44" font-weight="700">Camera ahead</text>
<text x="188" y="140" font-size="23">It recognises faces on our list.</text>
<text x="188" y="170" font-size="23">Other faces are not remembered.</text>
<text x="188" y="200" font-size="23">Pictures are deleted after 7 days.</text>
<path d="M188 228h370" stroke="#fff" stroke-width="3"/>
<text x="188" y="280" font-size="44" font-weight="700">Hay una cámara</text>
<text x="188" y="320" font-size="23">Reconoce las caras de nuestra lista.</text>
<text x="188" y="350" font-size="23">No recuerda otras caras.</text>
<text x="188" y="380" font-size="23">Las fotos se borran en 7 días.</text>
</svg>
"##;
