// B74. Keep the DB value as the filter key, even when a country has a localized label.
import countries from "./countries.json";
const atlas = new Map<string, typeof countries[number]>();
for (const country of countries) {
  atlas.set(country.code, country);
  for (const name of country.aliases) atlas.set(name, country);
}
export const geography = (name: string) => atlas.get(name);
export const countryName = (name?: string) => name ? geography(name)?.name ?? name : "";
export function placeName(place: { country?: string; region?: string; city?: string }) {
  return [...new Set([countryName(place.country), place.region, place.city].filter(Boolean))].join(" · ") || "미확인";
}
