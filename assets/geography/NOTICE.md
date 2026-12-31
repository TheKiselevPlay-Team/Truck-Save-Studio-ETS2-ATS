# GeoNames

Общий справочник городов и стран (cities.tsv.gz и countries.tsv) адаптирован из [GeoNames](https://www.geonames.org/export/). Лицензия на данные — [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). Названия отобраны, нормализованы и сжаты для локального поиска. Некоторые названия стран уточнены. Справочник неполный, совпадение по названию не гарантирует правильное определение страны.

The general offline index (cities.tsv.gz and countries.tsv) adapts [GeoNames](https://www.geonames.org/export/) geographical data under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Names have been filtered, normalized and compressed. Some country labels have been edited. GeoNames does not endorse this application.

To regenerate the index from source, put `cities500.zip`, `alternateNamesV2.zip` and `countryInfo.txt` from the [GeoNames export directory](https://download.geonames.org/export/dump/) in a local folder and run `python scripts/build-geography.py <folder>` from the repository. Updated dumps may produce different results. No game files are needed.

## ETS2

Файл `ets2.tsv` содержит соответствия игровых ID названиям и странам. В `ets2-locales.tsv` находятся переводы, применяемые только при совпадении страны. Словари составлены для редактора и не входят в выгрузку GeoNames. У разных модов могут совпадать ID. Названия по ID служат подсказками и не записываются в сохранение.

The editor's ETS2 dictionaries are maintained separately from the GeoNames export. `ets2.tsv` maps IDs to display names and countries. `ets2-locales.tsv` requires a matching country. Different mods may reuse IDs. These display labels do not change game saves.
