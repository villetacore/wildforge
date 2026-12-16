package world

import "math"

// Coastline in chart coordinates. Its two major inlets separate the tidal
// marshes on the west and the volcanic coast on the east from the dry south.
var coastline = [][2]float64{
	{.082, .32}, {.17, .24}, {.26, .21}, {.29, .164}, {.37, .147},
	{.44, .177}, {.53, .155}, {.62, .169}, {.70, .205}, {.75, .267},
	{.791, .242}, {.806, .263}, {.806, .311}, {.853, .369}, {.955, .404}, {.905, .482},
	{.93, .548}, {.864, .602}, {.799, .589}, {.756, .626}, {.812, .707},
	{.768, .801}, {.695, .858}, {.635, .858}, {.589, .874}, {.539, .917}, {.492, .862}, {.472, .79},
	{.374, .76}, {.334, .814}, {.275, .804}, {.216, .812}, {.154, .776}, {.102, .692},
	{.127, .606}, {.216, .526}, {.181, .472}, {.099, .482}, {.066, .405},
}

// landDistance returns signed distance to the uneven, hand-laid coast.
// Positive values lie inland.
func landDistance(x, y, n float64, seed uint32) float64 {
	fx := x/n + (FBM(x/52, y/52, seed^0xC0A5)-.5)*.069
	fy := y/n + (FBM(x/52+23, y/52, seed^0xC0A6)-.5)*.069
	distance := outlineDistance(fx, fy, coastline)
	distance += (FBM(x/13, y/13, seed^0x5EED) - .5) * .026

	// Small offshore islands are detached from the main routes.
	for _, island := range [][3]float64{
		{.083, .221, .028}, {.091, .263, .013}, {.093, .557, .026},
		{.064, .586, .013}, {.888, .667, .029}, {.929, .647, .014}, {.804, .87, .026},
	} {
		distance = math.Max(distance, island[2]-math.Hypot(fx-island[0], fy-island[1]))
	}
	return distance
}

func outlineDistance(fx, fy float64, outline [][2]float64) float64 {
	inside, minDist := false, 1.0
	for i, a := range outline {
		b := outline[(i+1)%len(outline)]
		dx, dy := b[0]-a[0], b[1]-a[1]
		t := math.Max(0, math.Min(1, ((fx-a[0])*dx+(fy-a[1])*dy)/(dx*dx+dy*dy)))
		dx, dy = fx-(a[0]+t*dx), fy-(a[1]+t*dy)
		minDist = math.Min(minDist, dx*dx+dy*dy)
		if (a[1] > fy) != (b[1] > fy) && fx < a[0]+(fy-a[1])*(b[0]-a[0])/(b[1]-a[1]) {
			inside = !inside
		}
	}
	distance := math.Sqrt(minDist)
	if !inside {
		distance = -distance
	}
	return distance
}

type chartPoint struct{ x, y float64 }

// The Vltara drops southwest out of the mountains, turns through Velhrad,
// and empties into the southern gulf. The city bridges share the central reach.
var vltara = []chartPoint{
	{.561, .202}, {.529, .223}, {.488, .251}, {.456, .337},
	{.479, .407}, {.514, .466}, {.516, .491}, {.517, .528},
	{.553, .596}, {.515, .685}, {.535, .755}, {.579, .85}, {.598, .98},
}

func (w *World) RiverX(y int) float64 {
	n := float64(w.Size)
	fy := float64(y) / n
	for i := 1; i < len(vltara); i++ {
		a, b := vltara[i-1], vltara[i]
		if fy <= b.y {
			return n * (a.x + (b.x-a.x)*smoothstep((fy-a.y)/(b.y-a.y)))
		}
	}
	return n * vltara[len(vltara)-1].x
}

func (w *World) carveWaterways() {
	n := float64(w.Size)
	for y := 0; y < w.Size; y++ {
		fy := float64(y) / n
		cx := w.RiverX(y)
		urban := 1 - smoothstep((math.Abs(fy-.5)-.08)/.045)
		half := 2.45*urban + (1-urban)*(3.1+2.6*smoothstep((fy-.62)/.23)+1.2*math.Sin(float64(y)/23))
		if fy >= vltara[0].y {
			w.carveChannel(y, cx, half)
		}
		if fy > .118 && fy < .395 {
			t := (fy - .118) / (.395 - .118)
			branch := n * (.258 + .214*smoothstep(t) + .018*math.Sin(3*math.Pi*t))
			if t > .79 {
				branch += (cx - branch) * smoothstep((t-.79)/.21)
			}
			w.carveChannel(y, branch, 1.4+1.15*t)
		}
		if fy > .485 && fy < .755 {
			t := (fy - .485) / .27
			tide := n * (.267 - .095*smoothstep(t) + .018*math.Sin(10*t))
			w.carveChannel(y, tide, .90+1.7*t)
		}
	}
	// The cold headwater lake, an oxbow, and shallow pools tucked into the mire.
	for _, lake := range [][4]float64{{.561, .202, .024, .018}, {.538, .682, .021, .034}, {.22, .655, .025, .04}} {
		for y := int((lake[1] - lake[3]) * n); y <= int((lake[1]+lake[3])*n); y++ {
			rel := (float64(y)/n - lake[1]) / lake[3]
			if math.Abs(rel) >= 1 {
				continue
			}
			edge := 0.94 + .12*math.Sin(float64(y)*.42)
			w.carveChannel(y, lake[0]*n, lake[2]*n*edge*math.Sqrt(1-rel*rel))
		}
	}
}

func (w *World) carveChannel(y int, x, half float64) {
	for col := int(x - half - 2); col <= int(x+half+2); col++ {
		if !w.InBounds(col, y) {
			continue
		}
		d := math.Abs(float64(col) + .5 - x)
		switch {
		case d < half:
			w.set(col, y, Water)
		case d < half+1.25 && w.at(col, y) == Grass:
			w.set(col, y, Sand)
		}
	}
}
