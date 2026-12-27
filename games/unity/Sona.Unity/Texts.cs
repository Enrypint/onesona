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
        ["toggles.none"] = ("The avatar has no toggles", "У аватара нет переключателей"),
        ["back"] = ("Back", "Назад"),
        ["more"] = ("More", "Ещё"),
        ["reactions"] = ("Reactions", "Реакции"),
        ["effect.on"] = ("Turn on", "Включить"),
        ["effect.off"] = ("Turn off", "Выключить"),
        ["effect.play"] = ("Play", "Показать"),
        ["effect.open"] = ("Open", "Открыть"),
        ["hint.click"] = ("A click keeps the wheel open", "Клик не закрывает колесо"),
        ["hint.back"] = ("Right click: back", "Правая кнопка: назад"),
        ["settings"] = ("Settings", "Настройки"),
        ["close"] = ("Close", "Закрыть"),
        ["on"] = ("On", "Вкл."),
        ["off"] = ("Off", "Выкл."),
        ["height"] = ("Height", "Рост"),
        ["height.own"] = ("Avatar's own", "свой"),
        ["height.game"] = ("Same as character", "как у персонажа"),
        ["size"] = ("Size", "Размер"),
        ["head"] = ("Head", "Голова"),
        ["swing"] = ("Physics", "Физика"),
        ["doll"] = ("Doll on the screen", "Кукла на экране"),
        ["doll.topLeft"] = ("Top left", "Слева вверху"),
        ["doll.topRight"] = ("Top right", "Справа вверху"),
        ["doll.bottomLeft"] = ("Bottom left", "Слева внизу"),
        ["doll.bottomRight"] = ("Bottom right", "Справа внизу"),
        ["doll.size"] = ("Doll size", "Размер куклы"),
        ["volume"] = ("Sound volume", "Громкость звуков"),
        ["textures"] = ("Texture size", "Размер текстур"),
        ["others"] = ("Others' avatars", "Чужие аватары"),
        ["online"] = ("Show my avatar to others", "Показывать мой аватар другим"),
        ["audience.everybody"] = ("Others see your avatar", "Другие видят ваш аватар"),
        ["audience.friends"] = ("Only friends with the code see it", "Видят только друзья с кодом"),
        ["audience.private"] = ("This avatar is private, others do not see it", "Этот аватар личный, другие его не видят"),
        ["audience.nobody"] = ("Only you see your avatar", "Аватар видите только вы"),
        ["network.offline"] = ("No connection to the avatar server", "Нет связи с сервером аватаров"),
        ["network.connecting"] = ("Connecting...", "Подключение..."),
        ["network.taken"] = ("Another computer already uses your name here", "Под вашим именем уже играют с другого компьютера"),
        ["microphone"] = ("Mouth moves with my microphone", "Рот двигается от микрофона"),
        ["microphone.none"] = ("No microphone found", "Микрофон не найден"),
    };

    public static bool Russian;

    public static string Get(string key) => Pick(All[key].English, All[key].Russian);

    /// <summary>For words that only one game has.</summary>
    public static string Pick(string english, string russian) => Russian ? russian : english;
}
