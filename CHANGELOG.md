# История изменений

[Скачать последнюю версию](https://github.com/TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS/releases/latest) · [Руководство](docs/guide.ru.md)

## 0.9.10 — 2 января 2027

### Что нового
- Исправлена запись российских номеров грузовиков и прицепов в «Свободном вводе». Редактор принимает русские буквы и записывает 12 стандартных букв серии символами из шрифта ETS2.
- Если на старом номере пропали буквы, откройте «Номерной знак», нажмите «Изменить номер» и подтвердите исправление. Повторный ввод не нужен. Регион сохраняется.
- Редактор перечисляет символы, которых нет в стандартном шрифте. Для них нужен совместимый мод. Запись проверена на сохранениях, отображение в игре пока не проверено.

### What's new
- Fixed missing letters on Russian truck and trailer plates in Custom text. The editor accepts Cyrillic input and saves the 12 standard series letters using matching glyphs from the ETS2 font.
- To repair a previously saved plate, open License plate, click Change plate and confirm. No retyping is required. The region code is preserved.
- The editor lists characters missing from the stock font. Those require a compatible mod. Save data has been checked, but the in-game display has not yet been verified.

## 0.9.9 — 2 января 2027

### Что нового
- В разделе «Прицеп» откройте «Статистика за всё время». Здесь можно изменить пробег на заказе, количество перевезённых грузов и общую массу доставленных грузов в килограммах.
- Введите количество целым числом. Для дробной массы можно использовать запятую или точку. Перед сохранением редактор покажет только изменённые значения.
- Правка касается журнала выбранного прицепа. Масса груза в текущем рейсе, история поездок и статистика других прицепов сохраняются. Отображение в игре пока не проверено.

### What's new
- Open All-time statistics under Trailers to edit distance on jobs, the number of cargoes delivered and their total weight in kilograms.
- Enter a whole number for the delivery count. Fractional weights accept a comma or a decimal point. The preview shows only changed values.
- Only the selected trailer’s log is updated. The current load, trip history and other trailers’ statistics are preserved. The in-game display has not yet been verified.

## 0.9.8 — 2 января 2027

### Что нового
- В разделе «Прицеп» вместо одометра появился «Пробег на заказе». Поле показывает и меняет расстояние за всё время в журнале выбранного прицепа.
- Количество и масса доставленных грузов, записи рейсов и старый одометр сохраняются. Переноса показаний одометра в статистику без вашего ввода нет.
- Если журнал не найден или привязан к нескольким прицепам, редактор блокирует правку. Отображение в самой игре пока не проверено.

### What's new
- In Trailers, Distance on jobs replaces the odometer. It reads and edits the all-time distance in the selected trailer’s utilization log.
- Cargo count, delivered weight, trip entries and the original odometer are preserved. The editor does not automatically copy odometer readings into job statistics.
- Editing is disabled when the log is missing or shared by multiple trailers. The in-game display has not yet been verified.

## 0.9.7 — 2 января 2027

### Что нового
- На российских номерах грузовиков и прицепов печатайте с клавиатуры прямо в левом поле номера. Панель с кнопками букв убрана.
- При вводе русской буквы вне стандартной серии редактор сам включает «Свободный ввод». Можно продолжать печатать без повторного щелчка. Код региона под флагом сохраняется.
- В разделе «Грузовик → Пробег» можно обновить журнал для таблицы «Мои грузовики», даже если одометр уже показывает нужное число. Синхронизация включена по умолчанию, когда доступен журнал. Недавние рейсы сохраняются. В самой игре отображение пока не проверено.

### What's new
- Type directly into the left field of Russian truck and trailer plates. The on-screen letter buttons have been removed.
- Typing a Russian letter outside the standard series switches the plate to Custom text automatically. Keep typing without clicking again. The region code below the flag stays in place.
- Trucks → Mileage can update the log for My Trucks even when the odometer is already correct. Sync is on by default when the truck log is available. Recent trips are preserved. The in-game display has not yet been verified.

## 0.9.6 — 2 января 2027

### Что нового
- На российских номерах грузовиков и прицепов можно печатать по-русски или выбирать буквы мышью на панели «Русские буквы» под номером.
- В режиме «Свободный ввод» доступны все 33 буквы, включая «Ё». Надпись может содержать до 12 символов. Отображение кириллицы в игре зависит от шрифта номера.
- Шаблон показывает 12 русских букв и записывает их латинские аналоги для игры. Поиск техники распознаёт оба варианта написания номера.

### What's new
- Type in Russian on truck and trailer plates for Russia or use the Russian letters panel below the plate.
- Custom text supports all 33 Russian letters, including Ё, in a plate text of up to 12 characters. Cyrillic display in the game depends on the plate font.
- The template displays 12 Russian letters and saves their Latin lookalikes for the game. Vehicle search accepts both spellings.

## 0.9.5 — 2 января 2027

### Что нового
- В разделе «Номерной знак» редактор теперь расположен выше характеристик техники. Исправлен случай, когда на грузовике был виден флаг России, а поле региона оказывалось за нижним краем окна.
- В «Грузовиках» и «Прицепах» поле региона под флагом выделено синей рамкой. При открытии российского номера или выборе России в списке стран программа при необходимости прокручивает страницу до обеих частей номера.

### What's new
- The license plate editor now appears above vehicle details. This fixes a layout issue where the Russian flag was visible on a truck but the region field was below the window edge.
- In Trucks and Trailers, a blue border marks the region field below the flag. Opening a Russian plate or choosing Russia in the country list scrolls both inputs into view when needed.

## 0.9.4 — 1 января 2027

### Что нового
- В «Грузовиках» и «Прицепах» с панели «Получатель» убрали поиск по профилю, слоту и дате. Профиль и сохранение выбираются в выпадающих списках.
- В режиме «Новая техника» у получателя осталось одно поле поиска — по городу гаража. Над ним показано, сколько гаражей подходит под запрос.

### What's new
- Removed the profile, slot and date search from the Recipient panel in Trucks and Trailers. Use the drop-down lists to select the profile and save.
- In New vehicle, the only search field in Recipient is garage search by city. The number of matching garages appears above it.

## 0.9.3 — 1 января 2027

### Что нового
- В «Грузовиках» и «Прицепах» российский номер можно редактировать прямо на макете. Слева вводятся буквы и цифры, справа под флагом России — код региона.
- Регион можно менять отдельно в режиме «По шаблону» и при свободном вводе. Код состоит из двух или трёх цифр, включая начальный ноль. При свободном вводе поле можно оставить пустым.
- При смене региона на номере с отдельным кодом сохраняются пробелы и дефисы в основном тексте. Положение флага и цифр в самой игре зависит от фона номера и модов.

### What's new
- Edit Russian plates directly in Trucks and Trailers. Enter the main plate text on the left and the region code below the Russian flag on the right.
- Change the region independently in both Template and Custom text modes. Codes have two or three digits and keep leading zeros. In Custom text mode the region is optional.
- Changing a separate region code preserves spaces and hyphens in the main plate text. The in-game position of the flag and digits depends on the plate background and mods.

## 0.9.2 — 1 января 2027

### Что нового
- В «Грузовиках» и «Прицепах» поиск гаража по городу теперь расположен ниже выбора профиля и слота. Когда панели стоят рядом, поля поиска гаража и техники находятся на одной высоте.
- В режиме «Новая техника» загрузите оба сохранения и выберите грузовик или прицеп у источника. Доступные гаражи появятся списком под полем поиска. Нажмите на город, чтобы выбрать гараж.
- Повторный щелчок по выбранной технике снимает выбор, скрывает гаражи и очищает поиск города. При смене техники гараж нужно выбрать заново.

### What's new
- In Trucks and Trailers, garage search now sits below the profile and save selectors. When the panels are side by side, the garage and vehicle search fields line up.
- In New vehicle, load both saves and select a source truck or trailer. Available garages appear in a list below the search field. Click a city to choose a garage.
- Click the selected source vehicle again to deselect it, hide the garage list and clear the city search. Choose a garage again when switching vehicles.

## 0.9.1 — 1 января 2027

### Что нового
- Щелчок над или под ползунком теперь прокручивает список на страницу. Выпадающий список остаётся открытым при прокрутке и закрывается при выборе пункта или щелчке снаружи.
- На полосах прокрутки во всех разделах появились стрелки для пошаговой прокрутки. В просмотре SII есть также стрелки влево и вправо.
- В «Грузовиках» и «Прицепах» на панели «Получатель» можно искать по имени профиля, слоту и дате. Чтобы выбрать профиль и слот, нажмите на результат. Поиск гаража по городу теперь виден на панели.

### What's new
- Click above or below the scrollbar thumb to move one page. Drop-down lists stay open while scrolling and close when you select an item or click outside.
- Scrollbars across the app now have arrows for small steps. The SII viewer also has left and right arrows for long lines.
- In Trucks and Trailers, search the Recipient panel by profile name, save slot and date. Select a result to choose the profile and slot together. Garage search by city is now visible on the panel.

## 0.9.0 — 1 января 2027

### Что нового
- В «Грузовиках» и «Прицепах» появились отдельные пункты «Ремонт», «Номерной знак» и «Пробег». У грузовиков также есть «Заправка». После записи редактор возвращается к выбранной технике.
- Для номеров доступны шаблоны и свободный ввод, 41 вариант ETS2 и 50 штатов ATS. Для России, Беларуси и Казахстана регион вводится отдельно. Для совместимых форматов доступны 15 флагов. Звёздочкой отмечены варианты для модов. Вид в игре может отличаться от предпросмотра.
- Пробег теперь можно менять и у прицепов. В ATS можно вводить мили. Для ремонта добавлена галочка полного восстановления деталей. Заправка и ремонт доступны для одной машины или всех собственных машин выбранного типа.

### What's new
- Trucks and Trailers have separate Repair, License plate and Mileage tabs. Trucks also have a Refuel tab. The editor returns to the selected vehicle after saving.
- Use templates or custom text for 41 ETS2 regions and all 50 US states in ATS. Russia, Belarus and Kazakhstan have a separate region field. Compatible layouts offer 15 flags. An asterisk marks mod-dependent options. In-game appearance may differ from the preview.
- Edit trailer mileage and enter miles in ATS. Repair can optionally restore permanent wear. Refuelling and repairs work on one vehicle or all owned vehicles of the selected type.

## 0.8.0 — 1 января 2027

### Что нового
- В режиме «Новая техника» можно бесплатно добавить копию собственного грузовика или одиночного прицепа с тюнингом в выбранный гараж получателя. Такая же модель у получателя не требуется.
- Грузовик занимает свободное место без водителя. Прицеп добавляется в список прицепов гаража. Номер и тюнинг сохраняются, пробег и износ обнуляются. Баланс и активная техника не меняются.
- Для изменения существующей техники той же модели есть кнопка «Перенести тюнинг». Оба режима показывают изменения до записи и создают резервную копию. Проверьте наличие нужных модов и DLC.

### What's new
- New vehicle mode adds a free copy of an owned truck or single trailer with its tuning to a garage of your choice. The recipient does not need to own the same model.
- Trucks use a free bay without a driver. Trailers go into the garage trailer list. Copies keep tuning and plates with zero mileage and wear. Balance and active vehicles stay unchanged.
- Use Transfer selected tuning for an existing vehicle of the same model. Both modes preview changes and create a backup before writing. Check required mods and DLC.

## 0.7.1 — 1 января 2027

### Что нового
- В «Грузовиках» и «Прицепах» появились две панели для клонирования тюнинга. Выберите профиль и сохранение источника и получателя в любом порядке, без перехода на главную.
- В каждом списке техники есть поиск по модели, номеру, гаражу и ID. После выбора донора у получателя показываются подходящие машины той же модели.
- Перед подтверждением видны оба профиля, сохранения и направление переноса. При смене получателя источник сохраняется, а разделы тюнинга нужно отметить заново.

### What's new
- Trucks and Trailers now have separate source and recipient panels for cloning tuning. Pick both profiles and saves in either order without going back to Home.
- Search each vehicle list by model, plate, garage or ID. Selecting a donor filters the recipient list to matching vehicles of the same model.
- Review both profiles, saves and the transfer direction before confirming. Changing the recipient keeps the donor and clears the selected sections.

## 0.7.0 — 1 января 2027

### Что нового
- В разделах «Грузовики» и «Прицепы» можно выбрать донора из другого профиля, другого сохранения или текущего слота. Нужна собственная техника той же модели в одной игре и одинаковом поддерживаемом формате сохранения.
- Переносите все доступные разделы тюнинга или отмечайте их по отдельности. Окраска переносится вместе с цветами, обвес — с креплениями. Пробег, госномер, гараж и груз остаются у получателя.
- Перед записью можно сравнить детали. Редактор проверяет ссылки и совместимость осей для колёс, а для кузова и шасси прицепа — конфигурацию прицепа. Создаётся резервная копия. Нужные моды и DLC проверьте отдельно.

### What's new
- Trucks and Trailers can now use a donor from another profile, another save or the current slot. Both vehicles must be owned and of the same model, in the same game and supported save format.
- Transfer all available tuning sections or select individual ones. Paint jobs include colours and accessories include their fittings. Mileage, registration, garage and cargo stay with the recipient.
- Compare parts before applying. The editor checks references, wheel layouts and trailer configurations for body and chassis transfers. It creates a backup before writing. Check required mods and DLC separately.

## 0.6.5 — 1 января 2027

### Что нового
- В GitHub Releases программа теперь поставляется в полном ZIP. Отдельно доступна контрольная сумма EXE.
- Встроенное обновление загружает ZIP, проверяет архив и EXE по SHA-256 и заменяет только программу. Настройки и резервные копии сохраняются.
- При переходе с 0.6.4 или более ранней версии один раз скачайте ZIP, закройте редактор и замените truck-save-studio.exe вручную. Дальше обновляйтесь в программе.

### What's new
- GitHub Releases now distributes the app in a complete ZIP. The EXE checksum is available separately.
- In-app updates download the ZIP, check both the archive and the executable with SHA-256, and replace only the program. Settings and backups are preserved.
- For 0.6.4 or earlier, download the ZIP once, close the editor and replace truck-save-studio.exe manually. Future updates can be installed inside the app.

## 0.6.4 — 31 декабря 2026

### Что нового
- Добавлены названия и страны для 158 пунктов модовых карт ETS2. Если карта передаёт только ID, редактор использует справочник. В разных модах один ID может означать разные места.
- Для 781 пункта подготовлены русские названия вместо автоматической транслитерации. Исправлены шесть названий со смешанной латиницей и кириллицей.
- Знак ≈ убран из списка городов. Если в другой сборке карт понадобится примерное написание, предупреждение появится в карточке города. Свои переводы сохраняют приоритет.

### What's new
- Added names and countries for 158 locations on ETS2 mod maps. When only an ID is available, the editor uses an offline index. Different mods can reuse the same ID.
- Added Russian names for 781 locations that previously used automatic transliteration. Fixed six names with mixed Cyrillic and Latin letters.
- Removed the ≈ prefix from the list. If another map needs a phonetic fallback, the city details will flag it. Personal translations still take priority.

## 0.6.3 — 31 декабря 2026

### Что нового
- На карте редактор ищет русские названия и недостающие страны в офлайн-справочнике GeoNames. Знак ≈ отмечает примерное написание кириллицей.
- Карта читает вложенные папки городов, крупные ZIP до 4 ГиБ и переводы модов с нумерованными ключами. Страну можно выбрать вручную. Выбор сохраняется при смене языка и не меняет сохранение игры.
- На GitHub доступен полный ZIP для Windows x64. Распакуйте его и запустите EXE. Отдельно скачивать программу, языки или справочник не нужно.

### What's new
- The map now looks up Russian names and missing countries in an offline GeoNames index. The ≈ symbol marks approximate Cyrillic spellings.
- The map reads nested city folders, ZIP archives up to 4 GiB and indexed mod translations. You can select a country manually. The choice follows language changes and leaves the game save untouched.
- GitHub now offers a complete Windows x64 ZIP. Extract it and run the included EXE. No separate program, language or map data download is needed.

## 0.6.2 — 31 декабря 2026

### Что нового

- В разделе «Карта» названия городов и стран меняются вместе с языком программы. В ATS рядом со страной показан штат. Поиск работает по городу, стране, штату и ID.
- Названия из установленных игр и DLC загружаются автоматически. Поддерживаемые локальные моды читаются в фоне. Если перевода нет, остаётся исходное название или ID. Свой перевод можно сохранить отдельно для каждого языка.

### What's new

- On the Map page, city and country names follow the interface language. ATS also shows the state. Search by city, country, state or ID.
- Names load automatically from the installed games and DLC. Supported local mods load in the background. Missing translations fall back to the original name or ID. Custom translations are saved separately for each language.

## 0.6.1 — 31 декабря 2026

### Что нового

- В разделе «Расшифровка SII» кнопки «Расшифровать и открыть в Проводнике» и «Сохранить game.sii как текст» теперь находятся на верхней панели вместе с остальными действиями. Кнопка Проводника остаётся на месте после расшифровки.

### What's new

- In SII decryption, “Decrypt and open in File Explorer” and “Save game.sii as text” are now on the top toolbar with the other actions. The File Explorer button stays in place after decoding.

## 0.6.0 — 30 декабря 2026

### Что нового

- **SII_Decrypt встроен в программу.** Больше не нужно отдельно скачивать декодер или указывать путь к нему. Выберите профиль и сохранение либо откройте файл в разделе «Расшифровка SII».
- Расшифровка работает без интернета на временной копии файла. После обновления старый путь к декодеру игнорируется.

### What's new

- **SII_Decrypt is built in.** You no longer need to download a separate decoder or set its path. Select a profile and save slot or open a file in the SII decryption section.
- Decoding works offline on a temporary copy of the file. The editor ignores the old decoder path after an update.

## 0.5.0 — 29 декабря 2026

### Что нового

- **Обновления внутри программы.** Откройте «Обновления», чтобы проверить версию, прочитать изменения и скачать новый EXE без перехода на сайт.
- **Уведомление при запуске.** Если вышла новая версия, в верхней панели появится кнопка с её номером. Автоматическую проверку можно отключить.
- **Установка по кнопке.** После проверки файла нажмите «Установить и перезапустить». Сначала сохраните или сбросьте правки профиля и карты. Настройки и резервные копии останутся на месте.
- **Что нового на двух языках.** Описание текущей версии доступно без интернета. Для нового выпуска редактор показывает тот же список изменений, что и GitHub Releases.

### What's new

- **In-app updates.** Open Updates to check the latest version, read release notes and download the EXE without opening a browser.
- **Startup notifications.** When a release is available, the toolbar shows its version. You can turn off automatic checks.
- **Install and restart.** Save or discard profile and map edits first. The editor verifies the download and keeps your settings and backups.
- **Bilingual release notes.** Read the installed version’s notes offline. New releases use the same notes published on GitHub.

## 0.4.0 — 29 декабря 2026

### Что нового

- **Открытие дорог без второго профиля.** В разделе «Карта» отметьте «Открыть дороги». Программа прочитает видимые дороги и развязки основной карты и DLC выбранного сохранения.
- **Перенос из другого профиля.** Можно выбрать совместимый слот своего или другого профиля. Уже исследованные участки сохраняются, повторные записи пропускаются.
- **Города и дороги отдельно.** Города можно открыть самостоятельно или вместе с дорогами. Если в выбранном слоте нет новых участков, изменения городов всё равно можно сохранить.
- **Предпросмотр изменений.** Рядом со старым и новым количеством объектов видно, сколько записей добавится. Если добавлять нечего, файл останется без изменений.

### Возможности первой публикации

Для ETS2 и ATS доступны редактирование баланса, опыта, уровня и навыков, просмотр SII, сохранение game.sii в текстовом виде и восстановление из резервной копии. Интерфейс переключается между русским и английским языками.

### Перед запуском

Создайте ручное сохранение, закройте игру и дождитесь синхронизации Steam. Для двоичных SII укажите доверенную копию `SII_Decrypt.exe` в настройках. Декодер устанавливается отдельно.

Автоматическое открытие дорог использует официальные карты Europe и USA. Для дорог модовых карт используйте перенос из совместимого сохранения. Процент исследования зависит от версии карты и установленных модов.
