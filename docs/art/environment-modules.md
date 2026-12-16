# Модули окружения Wildforge

Карта использует исходные клетки, высоты и границы проходимости. Клиент
рисует землю и архитектуру из небольших повторяемых материалов. Каждый
этаж обычного дома состоит из четырёх стеновых панелей. Окно, дверь,
угловой блок и карниз крепятся к фасаду отдельно. На крыше скаты и
фронтоны используют разные поверхности. Башни и другие ориентиры
сохраняют силуэты и собираются из своих частей.

| Атлас | Назначение |
|---|---|
| [ground.png](../../content/environment/ground.png) | Повторяемые покрытия земли, улиц, мостов, воды и лавы |
| [facades.png](../../content/environment/facades.png) | Плитка стен, древесина, штукатурка, камень и кровля |
| [panels.png](../../content/environment/panels.png) | Прозрачные накладки фасада, нарисованные прямо, чтобы их можно было ставить на любую стену |
| [nature.png](../../content/environment/nature.png) | Изометрические силуэты деревьев, руды, валунов и трав |
| [props.png](../../content/environment/props.png) | Отдельные мелкие объекты, включая фонари, лавки, костры и сундуки |

Атласы созданы встроенным ImageGen. Один модуль занимает ячейку 256×256.
Для повторяемых материалов сведены противоположные края, чтобы стыки
меньше выделялись. Прозрачные объекты выровнены по точке опоры.

## Промпты

- Земля. Сетка 4×4 повторяемых квадратных материалов при взгляде строго сверху. Луг, река, песок, хвойная подстилка, грунтовая тропа, осыпь, каменная кладка, плитняк, снег, болото, пепел, городская брусчатка, мшистый плитняк, лава, мостовая и доски. Приглушённая гуашь, без перспективы, рамок и объектов.
- Природа. Сетка 4×3 обособленных спрайтов на прозрачном фоне под изометрическую камеру 35,264°. Дуб, сосна, заснеженная ель, пальма, болотное дерево, горелое дерево, валуны, железная руда, серебряная руда, кварц, красная трава и трава. Чёткий силуэт и тёмные естественные оттенки.
- Мелкие объекты. Сетка 4×4 изометрических спрайтов с прозрачным фоном. Лавка, колодец, фонарь, стол, палатка, костёр, мельница, пшеница, сушилка, алтарь, колонна, святилище, пещера, путевой камень, арка портала и сундук. Покраска гуашью, самостоятельные объекты без рамок.

<details>
<summary>Материалы стен и крыш</summary>

```text
Original dark fantasy environment art for a tile-based isometric RPG, production TILEABLE material sheet. Exactly 4 columns by 4 rows, square cells filling the image edge to edge, every cell is a full-bleed seamless orthographic flat TEXTURE SWATCH with edges safe to repeat across planar walls. No isometric buildings, no perspective, no shadows from objects, no margins, no text. Painted material detail, fine warm dark contours, muted realistic earthy colors, matching medieval eastern European architecture. Top-to-bottom exact left-to-right order: row 1 warm aged ochre plaster with cracks (no trim); weathered dark gray rectangular limestone building blocks; dark brown overlapping vertical rough timber boards; beige ashlar sandstone bricks. Row 2 dark purplish volcanic basalt masonry; rough muddy gray-brown render for cottages; half-timber plaster tile, cream plaster with dark beams around each repeated bay of an old facade, no windows; gray worn rock cliff blocks. Row 3 warm baked red clay staggered roof tiles; dark charcoal slate staggered roof tiles; mossy cedar shingles; weathered gray-green oxidized copper roof sheets. Row 4 old stone trim block close to grey slate; dark burgundy roof shingle; solid reddish oak smooth boards suitable for door and trim; ornate but thin carved pale sandstone repeating frieze. All texture cells only, painted gouache, full square atlas 4x4.
```

</details>

<details>
<summary>Накладные детали</summary>

```text
One original game asset atlas of MODULAR FACADE CUTOUTS for a painted medieval isometric role playing game. Each piece faces DIRECTLY front head-on, flat orthographic front view: the game attaches it to separate wall planes and projects those planes into isometric view. No full buildings, no ground, no UI text, no texture samples behind pieces, no cast shadows. True transparent background. 4 columns × 3 rows, exactly one isolated complete centered modular part in each equal cell with generous spacing. Exact order left to right: row 1 square dark oak shuttered window with amber glow within; narrow pointed Gothic tracery window dark teal; arched reinforced wooden door in black iron frame; double timber gate with rubbed chalky weathered finish. Row 2 long horizontal carved stone cornice trim; narrow vertical stone corner quoin column; short vertical rough timber beam; long horizontal dark wood fascia strip. Row 3 red cloth medieval pennant blank; ornate circular astronomical clock face dark bronze with engraved ticks, no writing; shallow arched limestone entrance frame only, open alpha through the hole; repeating stone crenellation cap piece. Weathered gouache realistic tiny handpainted game asset with clear outline and restrained natural muted colors. Every cell independent and separate, 12 pieces.
```

</details>
