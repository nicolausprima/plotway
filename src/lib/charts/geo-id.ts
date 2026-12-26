/** Compact offline Indonesia schematic GeoJSON + major city coordinates for ECharts Map */
export const ID_GEO_JSON = {
  type: "FeatureCollection",
  features: [
    {
      type: "Feature",
      properties: { name: "Sumatera" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [95.3, 5.5], [99.5, 3.6], [103.6, 0.8], [105.9, -2.5], [105.7, -5.9],
            [104.2, -5.6], [101.0, -2.8], [97.4, 1.8], [95.3, 5.5],
          ],
        ],
      },
    },
    {
      type: "Feature",
      properties: { name: "Jawa" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [105.9, -6.0], [109.2, -6.8], [112.7, -7.2], [114.6, -8.2],
            [114.4, -8.7], [111.0, -8.1], [106.5, -7.1], [105.9, -6.0],
          ],
        ],
      },
    },
    {
      type: "Feature",
      properties: { name: "Kalimantan" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [109.0, 1.2], [115.0, 4.0], [118.2, 2.2], [117.5, -1.5],
            [115.8, -3.9], [111.5, -3.2], [109.0, -0.5], [109.0, 1.2],
          ],
        ],
      },
    },
    {
      type: "Feature",
      properties: { name: "Sulawesi" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [119.3, 0.6], [124.8, 1.5], [124.5, 0.8], [121.6, -1.8],
            [122.7, -4.4], [120.2, -3.2], [119.4, -5.2], [118.8, -2.2], [119.3, 0.6],
          ],
        ],
      },
    },
    {
      type: "Feature",
      properties: { name: "Bali & Nusa Tenggara" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [115.0, -8.2], [119.0, -8.4], [123.6, -10.2], [123.2, -10.6],
            [118.6, -8.9], [115.0, -8.7], [115.0, -8.2],
          ],
        ],
      },
    },
    {
      type: "Feature",
      properties: { name: "Papua" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [131.0, -1.0], [136.5, -1.8], [140.9, -2.6], [140.9, -8.8],
            [137.0, -5.4], [133.0, -4.0], [131.0, -1.0],
          ],
        ],
      },
    },
  ],
};

export const ID_REGION_COORDS: Record<string, [number, number]> = {
  jakarta: [106.8456, -6.2088],
  surabaya: [112.7521, -7.2575],
  bandung: [107.6191, -6.9175],
  medan: [98.6722, 3.5952],
  makassar: [119.4327, -5.1477],
  semarang: [110.4203, -6.9667],
  yogyakarta: [110.3695, -7.7956],
  denpasar: [115.2167, -8.65],
  bali: [115.2167, -8.4095],
  palembang: [104.7458, -2.9761],
  balikpapan: [116.8312, -1.2379],
  pontianak: [109.3425, -0.0263],
  manado: [124.8421, 1.4748],
  jayapura: [140.7181, -2.5337],
  sumatera: [101.4478, -0.5],
  jawa: [110.0, -7.2],
  kalimantan: [114.0, -0.5],
  sulawesi: [120.5, -2.5],
  papua: [137.0, -4.5],
  // Schematic quadrant coordinates for sample_retail_sales.csv regions (North, East, South, West)
  north: [116.5, 2.0],
  east: [133.5, -3.5],
  south: [116.0, -7.8],
  west: [102.5, -1.5],
};
