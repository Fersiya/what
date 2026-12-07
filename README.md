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
discord-launcher shortcut               ярлык с иконкой на рабочем столе
discord-launcher autostart-on|off       автозапуск с задержкой 20 с, свёрнутым
discord-launcher --channel DiscordCanary run
```

## Что ускоряет
- на время старта (~40 с) повышает приоритет процессов Discord, потом возвращает обычный;
- автоочистка кэша `Cache`, если он больше 500 МБ (`--cache-limit-mb`, `--no-clean`);
- автозапуск с задержкой, чтобы Discord не тормозил загрузку Windows;
- не запускает второй экземпляр.

Готовый .exe: Actions -> последний запуск Build -> Artifacts.
