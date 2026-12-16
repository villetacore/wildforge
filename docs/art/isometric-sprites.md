# Изометрические спрайты Wildforge

Камера ортографическая и смотрит вдоль пространственной диагонали уровня.
Поворот вокруг вертикали составляет 45°, угол над горизонтом — 35,264°.
Одинаковые отрезки по трём осям имеют одинаковую длину на экране. Эта
проекция используется в городе, на поверхности, в подземельях и в
офлайн-сцене моста.

Для каждой фигуры есть два передних и два задних ракурса в три четверти.
Порядок ракурсов на листе соответствует направлениям на экране ↙, ↘, ↗, ↖.
Тень на земле рисует движок. Материалы улиц, крыш и мостов наносятся на
геометрию в её собственных координатах и получают наклон от камеры.

Силуэт важнее мелких деталей. Рыцаря выделяет охристый плащ, у скелета светлая
кость и вытертая бирюзовая ткань. У зверей холодные серые и тёплые бурые тона,
у разбойников — выцветшие красные ткани, у магических существ — холодные
акценты. Контуры тёмные, свет похож на гуашь. Цвет стихии слегка окрашивает
спрайт, ранговые кольца и свет остаются частью игрового вида.

- [Рыцарь](../../content/bridge_test/hero-painted.png) и [скелет](../../content/bridge_test/skeleton-painted.png)
  используют листы 22×4 ячейки по 144 пикселя. В каждой строке шесть слотов
  стойки, восемь бега и восемь удара. Рисованных ключевых поз две, четыре и
  три соответственно. Повторы задают выдержку.
- [Лист стоек бестиария](../../content/bestiary-painted.png) хранит исходные ракурсы
  14 семейств. Стойка скелета находится на отдельном листе. Эти рисунки
  используются как опоры для новых покадровых циклов.
- Игровые персонажи пока используют силуэт рыцаря с оттенком брони.

Рыцарь и скелет нарисованы встроенным ImageGen с листов поз, снятых под
изометрической камерой с [моделей KayKit](../../content/models/README.md).
Для бестиария использованы предыдущие рисунки как образец дизайна и
изометрический лист рыцаря как образец ракурсов. Итоговые листы нарезаны
и выровнены по точке опоры.

## Промпты ImageGen

<details>
<summary>Рыцарь</summary>

```text
Use case: style-transfer. Wildforge game atlas for actual production. Repaint every pose from image 1, exactly 4 rows x 9 columns. Image 1 is the authoritative true-isometric pose and layout reference; image 2 is the prior hand-painted asset to match for identity, palette and texture only. Keep the underlying 3D reference pose and yaw, including both front three-quarter rows revealing the face from opposite sides, then both rear three-quarter rows. Row order is SW, SE, NE, NW. Keep one sprite centered per cell with clearance, preserve 2 standing, 4 strides, 3 strike poses in each row. Same 2D gouache, charcoal contours and contrast as image 2, no visual drift. Closed steel helmet, ochre cape, exactly one sword in the right hand, wide sword arcs. In screen terms: SW (face visible and aimed diagonally lower left), SE (face visible and aimed diagonally lower right), NE (back visible and aimed diagonally upper right), NW (back visible and aimed diagonally upper left). Each is turned 45 degrees from straight front or straight back. No head-on, flat side profile or direct rear pose. Exactly equal foreshortening of X and Y ground axes: true isometric orthographic camera with yaw 45 degrees and elevation 35.264 degrees. Characters stand vertical within the camera, with visible top and two sides. Do not draw a tile, pedestal, footprint, shadow, labels or ground. Transparent background, full figures and consistent spacing.
```

</details>

<details>
<summary>Скелет</summary>

```text
Create a new true-isometric painted skeleton animation atlas, painting directly over the rendered poses in image 1. Image 1 ONLY defines all positions, facing and camera; use it for the strict 9 columns by 4 rows geometry. Image 2 is a close-up of the costume and ink style only; its viewing direction must not be used. Use the same fixed 35.264° overhead orthographic viewpoint as image 1. Row 1 body and skull point diagonally down-left, both eye sockets visible in a left three-quarter angle. Row 2 body and skull point diagonally down-right, both eye sockets visible in a right three-quarter angle. Row 3 face is turned away entirely, skull and spine turn diagonally towards the upper-right corner, one rear shoulder and the flank seen. Row 4 again face turned away entirely, skull and spine turn diagonally towards upper-left corner, reverse flank. No perfectly frontal, profile, or symmetrical rear views. Redesign the angles, not the costume. Populate every cell with a full skeleton, unarmed clenched fist punches in the last three cells of each row. First two cells idle, next four run. Dark ink, warm beige bones, dark teal scarf, muted gray tattered cloth. Precisely equal cells full image edge-to-edge, no lines, shadows, text, or props; actual transparency around each figure.
```

</details>

<details>
<summary>Звери</summary>

```text
Use case: style-transfer. Wildforge game atlas for actual production. Draw a faithful true-isometric redraw of the production atlas in image 1. Image 1 determines the species, their row order, palette and hand-inked gouache rendering. Image 2 is the true-isometric angle and column-order reference, not a subject. Keep exactly 4 rows of creatures, each row a single species and exactly four sprite cells. Use the same species and drawing identity as the corresponding row of image 1. Redraw every figure, rotate their anatomy to match the angle of the correct column in image 2. Important: first and second are two distinct front three-quarter views; third and fourth are two distinct rear three-quarter views. In screen terms: SW (face visible and aimed diagonally lower left), SE (face visible and aimed diagonally lower right), NE (back visible and aimed diagonally upper right), NW (back visible and aimed diagonally upper left). Each is turned 45 degrees from straight front or straight back. No head-on, flat side profile or direct rear pose. Exactly equal foreshortening of X and Y ground axes: true isometric orthographic camera with yaw 45 degrees and elevation 35.264 degrees. Characters stand vertical within the camera, with visible top and two sides. Do not draw a tile, pedestal, footprint, shadow, labels or ground. Transparent background, full figures and consistent spacing.
```

</details>

<details>
<summary>Нежить и разбойники</summary>

```text
Use case: style-transfer. Wildforge game atlas for actual production. Draw a faithful true-isometric redraw of the production atlas in image 1. Image 1 determines the species, their row order, palette and hand-inked gouache rendering. Image 2 is the true-isometric angle and column-order reference, not a subject. Keep exactly 4 rows of creatures, each row a single species and exactly four sprite cells. Use the same species and drawing identity as the corresponding row of image 1. Redraw every figure, rotate their anatomy to match the angle of the correct column in image 2. Important: first and second are two distinct front three-quarter views; third and fourth are two distinct rear three-quarter views. In screen terms: SW (face visible and aimed diagonally lower left), SE (face visible and aimed diagonally lower right), NE (back visible and aimed diagonally upper right), NW (back visible and aimed diagonally upper left). Each is turned 45 degrees from straight front or straight back. No head-on, flat side profile or direct rear pose. Exactly equal foreshortening of X and Y ground axes: true isometric orthographic camera with yaw 45 degrees and elevation 35.264 degrees. Characters stand vertical within the camera, with visible top and two sides. Do not draw a tile, pedestal, footprint, shadow, labels or ground. Transparent background, full figures and consistent spacing.
```

</details>

<details>
<summary>Магические существа</summary>

```text
Use case: style-transfer. Wildforge game atlas for actual production. Draw a faithful true-isometric redraw of the production atlas in image 1. Image 1 determines the species, their row order, palette and hand-inked gouache rendering. Image 2 is the true-isometric angle and column-order reference, not a subject. Keep exactly 3 rows of creatures, each row a single species and exactly four sprite cells. Use the same species and drawing identity as the corresponding row of image 1. Redraw every figure, rotate their anatomy to match the angle of the correct column in image 2. Important: first and second are two distinct front three-quarter views; third and fourth are two distinct rear three-quarter views. In screen terms: SW (face visible and aimed diagonally lower left), SE (face visible and aimed diagonally lower right), NE (back visible and aimed diagonally upper right), NW (back visible and aimed diagonally upper left). Each is turned 45 degrees from straight front or straight back. No head-on, flat side profile or direct rear pose. Exactly equal foreshortening of X and Y ground axes: true isometric orthographic camera with yaw 45 degrees and elevation 35.264 degrees. Characters stand vertical within the camera, with visible top and two sides. Do not draw a tile, pedestal, footprint, shadow, labels or ground. Transparent background, full figures and consistent spacing.
```

</details>

<details>
<summary>Крылатые</summary>

```text
Use case: style-transfer. Wildforge game atlas for actual production. Draw a faithful true-isometric redraw of the production atlas in image 1. Image 1 determines the species, their row order, palette and hand-inked gouache rendering. Image 2 is the true-isometric angle and column-order reference, not a subject. Keep exactly 3 rows of creatures, each row a single species and exactly four sprite cells. Use the same species and drawing identity as the corresponding row of image 1. Redraw every figure, rotate their anatomy to match the angle of the correct column in image 2. Important: first and second are two distinct front three-quarter views; third and fourth are two distinct rear three-quarter views. In screen terms: SW (face visible and aimed diagonally lower left), SE (face visible and aimed diagonally lower right), NE (back visible and aimed diagonally upper right), NW (back visible and aimed diagonally upper left). Each is turned 45 degrees from straight front or straight back. No head-on, flat side profile or direct rear pose. Exactly equal foreshortening of X and Y ground axes: true isometric orthographic camera with yaw 45 degrees and elevation 35.264 degrees. Characters stand vertical within the camera, with visible top and two sides. Do not draw a tile, pedestal, footprint, shadow, labels or ground. Transparent background, full figures and consistent spacing.
```

</details>

## Покадровые циклы врагов

В основном клиенте каждый из 15 видов загружает свой [атлас анимации](../../content/enemies).
У всех четыре диагональных ракурса и десять ячеек в строке. Ячейки 0–1
отвечают за стойку, 2–5 за бег, полёт или прыжки, 6 за замах, 7 за контакт,
8 за восстановление и 9 за реакцию на попадание или оглушение. Сервер
передаёт направление атаки и момент перехода от замаха к удару.

Новые кадры нарисованы встроенным ImageGen по предыдущим рисункам каждого
семейства. Кадры нарезаны и зарегистрированы по одной точке опоры.
Предыдущий лист стойки служит первым кадром покоя.

<details>
<summary>Промпты движения и ударов</summary>

Общая часть для 14 семейств.

```text
Use case: style-transfer. Asset: original Wildforge in-game animated sprite atlas. Image 1 defines the original character identity and four directions. Create one production animation sprite sheet, exactly FOUR horizontal rows by NINE columns, exactly 36 full separate sprites, on genuine transparency. Match the reference hand-painted old-school dark fantasy gouache rendering, angle, proportions, color, and details. Camera identical in all cells: true orthographic isometric elevation 35.264 and yaw 45. Rows in this exact order: facing down-left front 3/4, down-right front 3/4, up-right rear 3/4, up-left rear 3/4. The same row's direction is retained throughout. Every cell evenly spaced and exactly aligned with full page, 10 percent margin around the silhouette, no loose objects, text, guides, markers, UI, cast shadows, or ground. All limbs and weapons contained within their own cell. Make each action pose distinct. Columns in exact order: 1 alert breathing idle; 2–5 four successive distinct movement phases; 6 noticeable attack preparation; 7 attack full contact and reach; 8 recover after attack; 9 distinctive pain recoil pose, one step leaning back with bent joints.
```

- **wolf** A gray wolf. Movement phases: stretched gallop with forepaws reaching, gathered, swapped rear stride, suspended. Attack animation: crouch with bared teeth, spring open-jawed, forepaws down to recover.
- **bear** A cinnamon brown bear. Movement phases: heavy alternating gallop and deep body shift, clearly different paw contacts. Attack animation: rears onto hind legs, rakes forward with one large claw, lands.
- **boar** A bristled boar with ivory tusks. Movement phases: short lively four-hoof gallop with body pitch, not a series of standing poses. Attack animation: heels dig in and tusks lower, violently tosses its head forward, braces back.
- **spider** A purple-charcoal spider, eight legs. Movement phases: alternating raised leg clusters in four distinct scuttling steps. Attack animation: body pulls back and raises front legs, fangs and forelegs lunge, settles.
- **ghoul** The moss-gray stooped ghoul with long claws. Movement phases: staggering four distinct running steps, alternating arms and feet. Attack animation: both shoulders pull back, sweeps one claw out in direction of motion, retracts.
- **bandit** The red-cowled leather-clad bandit with one dagger. Movement phases: alternating animated foot strikes and weapon held low, red cape follows. Attack animation: cocks dagger near shoulder, lunges with dagger visibly fully extended, withdraws dagger.
- **cultist** The burgundy robed masked cultist with a gold-tipped wooden staff. Movement phases: four alternating strides visible at hem, robe billows. Attack animation: raises staff, points it straight out with arm and body fully extended, lowers staff, no magic FX required.
- **ogre** Bulky purple gray ogre with heavy wooden club. Movement phases: heavy alternating stretched strides with torso counter-pose. Attack animation: raises club overhead, slams toward floor and fully follows through, pulls club back.
- **slime** Translucent dull green slime. Movement phases: four alternating shapes for bouncing: squashed, rising on rounded base, elongated aloft, compressed landing. Attack animation: pulls back with a tense flat base, extends a single rounded tendril toward its facing, shrinks to resting body.
- **golem** Dark basalt humanoid stone golem with thin blue runes. Movement phases: heavy stomping steps with alternating arms and feet. Attack animation: raises a stone fist, thrusts that same fist forward, winds shoulder back.
- **wisp** Blue white flame spirit without limbs. Movement phases: four different stretching directional flame tongues and visible core shift. Attack animation: contracts as energy gathers, streams forward into a distinct directional flare, collapses to current size; all effects connected to sprite.
- **bat** Purple-black giant bat. Movement phases: alternating four-stage wing motion high upstroke, spread, low downstroke, partially folded. Attack animation: brings wings up and bares teeth, lunges with open jaws and half-folded wings, opens wings to steady.
- **imp** Rust-red winged horned imp without weapons. Movement phases: four distinct wingbeat and knee phase combinations. Attack animation: draws right hand behind shoulder, extends claw in a throwing gesture, recoils with wings spread.
- **drake** Rust red horned drake with folded wings and long tail. Movement phases: gallop using alternating forelegs and tail counterbalance. Attack animation: head arches back, bites forward with extended neck and open mouth, jaws shut and neck recovers.

**Скелет**

```text
Use case: style-transfer. Asset: original Wildforge in-game animated sprite atlas. Image 1 defines the original skeletal brawler's cracked ivory skull, dark teal scarf, and four directions. Make exactly 4 rows x 9 columns with 36 full separate sprites, true transparent background; 10% margin around every sprite, evenly spaced cells across the whole image. Same painterly hand-inked gouache detail, orthographic true isometric elevation 35.264 and yaw 45. Rows in this exact order: facing down-left front 3/4; down-right front 3/4; up-right rear 3/4; up-left rear 3/4. The same row's direction is retained throughout. Columns in exact order: 1 alert breathing idle, fists close; 2–5 four successive distinct running phases, alternating strides and fists; 6 cocks its right fist near ribs; 7 punches forward with right arm fully extended; 8 retracts fist and settles; 9 recoils backward head and shoulders with knees bent and hands apart. Movements distinct with recognizable stable character. No ground, text, figures outside cells, weapons, armor or extra objects.
```

</details>
