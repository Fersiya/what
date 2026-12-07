# discord-launcher

Быстрый лаунчер Discord на Rust (Windows). Ничего не меняет в файлах Discord.

## Команды

```
discord-launcher run                    запуск (по умолчанию)
discord-launcher run --minimized        запуск свёрнутым
discord-launcher run --delay 20         запуск через 20 секунд
discord-launcher run -- --some-flag     свои аргументы клиента
discord-launcher restart                перезапуск
discord-launcher kill                   закрыть все процессы Discord
discord-launcher clean                  очистить кэш (Discord должен быть закрыт)
discord-launcher info                   где Discord и сколько занимает кэш
discord-launcher tray                   иконка в трее с меню (резидентный режим)
discord-launcher tray --launch          то же + сразу запустить Discord
discord-launcher shortcut               ярлык «запустить Discord» с иконкой
discord-launcher shortcut --tray        ярлык «трей + Discord»
discord-launcher autostart-on|off       автозапуск трея с Windows (Discord стартует свёрнутым через 20 с)
discord-launcher --channel DiscordCanary run
```

## Трей
Меню: статус Discord (обновляется каждые 3 с), запуск, перезапуск, закрытие,
очистка кэша, переключатель автозапуска, выход. Двойной клик по иконке запускает Discord.
Второй экземпляр трея не открывается.

## Что ускоряет
- на время старта (~40 с) повышает приоритет процессов Discord, потом возвращает обычный;
- автоочистка кэша `Cache`, если он больше 500 МБ (`--cache-limit-mb`, `--no-clean`);
- автозапуск с задержкой, чтобы Discord не тормозил загрузку Windows;
- не запускает второй экземпляр.

Готовый .exe: Actions -> последний запуск Build -> Artifacts.
