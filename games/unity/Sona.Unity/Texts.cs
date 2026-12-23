using System.Collections.Generic;

namespace Sona.Unity;

/// <summary>The words of the menus in English and Russian. A game says which language it runs in.</summary>
public static class Texts
{
    static readonly Dictionary<string, (string English, string Russian)> All = new()
    {
        ["title"] = ("Avatars", "Аватары"),
        ["none"] = ("No avatar", "Без аватара"),
        ["none.detail"] = ("The game's own character", "Персонаж самой игры"),
        ["loading"] = ("Loading avatar...", "Загрузка аватара..."),
        ["folder"] = ("Open folder", "Открыть папку"),
        ["toggles"] = ("Toggles", "Переключатели"),
        ["toggles.none"] = ("Your avatar has no toggles", "У вашего аватара нет переключателей"),
        ["wheel.on"] = ("Release to turn on", "Отпустите, чтобы включить"),
        ["wheel.off"] = ("Release to turn off", "Отпустите, чтобы выключить"),
        ["wheel.nothing"] = ("Point at a toggle", "Выберите переключатель"),
        ["wheel.more"] = ("Scroll for more", "Остальные — колёсиком мыши"),
        ["settings"] = ("Settings", "Настройки"),
        ["close"] = ("Close", "Закрыть"),
        ["on"] = ("On", "Вкл."),
        ["off"] = ("Off", "Выкл."),
        ["height"] = ("Height", "Рост"),
        ["height.own"] = ("Avatar's own", "как у аватара"),
        ["height.game"] = ("Same as player", "как у игрока"),
        ["doll"] = ("Paper doll", "Кукла на экране"),
        ["doll.topLeft"] = ("Top left", "Слева вверху"),
        ["doll.topRight"] = ("Top right", "Справа вверху"),
        ["doll.bottomLeft"] = ("Bottom left", "Слева внизу"),
        ["doll.bottomRight"] = ("Bottom right", "Справа внизу"),
        ["doll.size"] = ("Doll size", "Размер куклы"),
        ["volume"] = ("Reaction sounds", "Звуки реакций"),
        ["textures"] = ("Texture limit", "Предел текстур"),
        ["others"] = ("Other players' avatars", "Чужие аватары"),
        ["relay"] = ("Relay", "Ретранслятор"),
        ["relay.paste"] = ("Click to paste an address from a friend", "Нажмите, чтобы вставить адрес от друга"),
        ["relay.none"] = ("Not set", "Не задан"),
        ["relay.unset"] = ("Without a relay, only you can see your avatar.", "Без ретранслятора ваш аватар видите только вы."),
        ["relay.offline"] = ("Not connected", "Нет соединения"),
        ["relay.connecting"] = ("Connecting...", "Подключение..."),
        ["relay.online"] = ("Connected", "Подключено"),
    };

    public static bool Russian;

    public static string Get(string key) => Russian ? All[key].Russian : All[key].English;
}
