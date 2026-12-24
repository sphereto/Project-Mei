# M4b: weather and web search

Status: built. Checked on Linux against a stand-in weather server. Not run against the real service or on Windows.

## How to use it

- Put your city in **Settings** (`City` or `City, Country`).
- `what's the weather`, `weather tomorrow`, `will it rain tomorrow`, `weather in Cebu`
- `search the web for …`, `search for …`, `google …`, `look up …` open Google in your browser.

## What leaves your PC

- Weather: only the city name, then its coordinates, sent to Open-Meteo, and only when you ask.
- Search: the words go to Google through your own browser.
- Neither goes to your AI service or into the chat transcript.

Weather data by [Open-Meteo.com](https://open-meteo.com/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The free service is for non-commercial use only; selling the app would need a paid plan.

## Limits

Celsius only, today and tomorrow only, English city lookup.
