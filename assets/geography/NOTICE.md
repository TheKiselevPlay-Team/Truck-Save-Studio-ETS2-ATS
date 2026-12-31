# GeoNames

Встроенный справочник городов и стран адаптирован из [GeoNames](https://www.geonames.org/export/). Лицензия на данные — [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). Названия отобраны, нормализованы и сжаты для локального поиска. Некоторые названия стран уточнены. Справочник неполный, совпадение по названию не гарантирует правильное определение страны.

The offline index adapts [GeoNames](https://www.geonames.org/export/) geographical data under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Names have been filtered, normalized and compressed. Some country labels have been edited. GeoNames does not endorse this application.

To regenerate the index from source, put `cities500.zip`, `alternateNamesV2.zip` and `countryInfo.txt` from the [GeoNames export directory](https://download.geonames.org/export/dump/) in a local folder and run `python scripts/build-geography.py <folder>` from the repository. Updated dumps may produce different results. No game files are needed.
