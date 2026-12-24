use gpui::{
    App, AppContext, Bounds, Entity, KeyBinding, Menu, MenuItem, Size, TitlebarOptions, Window,
    WindowAppearance, WindowBounds, WindowOptions, actions, point, px, size,
};
use rookery::tokens::Modo;
use rookery::ui::{Palco, acoes, iniciar, trocar_glifo};

use crate::endereco::{APP, Endereco};
use crate::marca::{MAGPIE, MOLDURA};
use crate::tela::{Tela, Vigilia};

const TAMANHO_INICIAL: Size<f32> = Size {
    width: 1440.0,
    height: 900.0,
};
const MENOR_TAMANHO: Size<f32> = Size {
    width: 344.0,
    height: 480.0,
};
const BOTOES_DA_JANELA: (f32, f32) = (16.0, 15.0);

pub const CONTEXTO_DOS_ITENS: &str = "Itens";

actions!(
    magpie,
    [
        AdicionarAPasta,
        Encerrar,
        EscolherPasta,
        FecharJanela,
        Importar,
        MoverParaLixeira,
        NovaPasta,
        VerDeFora
    ]
);

pub fn preparar(modo: Modo, cx: &mut App) -> gpui::Result<()> {
    iniciar(cx, MAGPIE, modo)?;
    trocar_glifo(cx, MOLDURA);
    Ok(())
}

pub fn abrir(endereco: Endereco, vigilia: Vigilia, cx: &mut App) {
    preparar(modo_do_sistema(cx.window_appearance()), cx).expect("as fontes vêm no pacote");
    ligar_o_menu(cx);
    let abertura = cx.open_window(opcoes(cx), move |janela, cx| {
        raiz(endereco, vigilia, janela, cx)
    });
    cx.spawn(async move |cx| {
        let aberta = abertura.await;
        cx.update(|cx| match aberta {
            Ok(_) => cx.activate(true),
            Err(erro) => {
                eprintln!("{erro}");
                cx.quit();
            }
        });
    })
    .detach();
}

pub fn raiz(
    endereco: Endereco,
    vigilia: Vigilia,
    janela: &mut Window,
    cx: &mut App,
) -> Entity<Palco> {
    let tela = cx.new(|cx| Tela::nova(endereco, vigilia, janela, cx));
    cx.new(|cx| Palco::novo(tela, janela, cx))
}

pub const fn modo_do_sistema(aparencia: WindowAppearance) -> Modo {
    match aparencia {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Modo::Claro,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Modo::Escuro,
    }
}

fn opcoes(cx: &App) -> WindowOptions {
    let (esquerda, topo) = BOTOES_DA_JANELA;
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(TAMANHO_INICIAL.width), px(TAMANHO_INICIAL.height)),
            cx,
        ))),
        window_min_size: Some(size(px(MENOR_TAMANHO.width), px(MENOR_TAMANHO.height))),
        titlebar: Some(TitlebarOptions {
            title: Some(APP.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(esquerda), px(topo))),
        }),
        ..WindowOptions::default()
    }
}

fn ligar_o_menu(cx: &mut App) {
    cx.on_action(|_: &Encerrar, cx| cx.quit());
    cx.on_action(|_: &FecharJanela, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Encerrar, None),
        KeyBinding::new("cmd-w", FecharJanela, None),
        KeyBinding::new("cmd-shift-i", Importar, None),
        KeyBinding::new("cmd-v", acoes::Colar, None),
        KeyBinding::new("cmd-shift-n", NovaPasta, None),
        KeyBinding::new("cmd-backspace", MoverParaLixeira, Some(CONTEXTO_DOS_ITENS)),
        KeyBinding::new("backspace", MoverParaLixeira, Some(CONTEXTO_DOS_ITENS)),
        KeyBinding::new("delete", MoverParaLixeira, Some(CONTEXTO_DOS_ITENS)),
        KeyBinding::new("f", EscolherPasta, Some(CONTEXTO_DOS_ITENS)),
    ]);
    cx.set_menus([
        Menu::new(APP).items([MenuItem::action("Encerrar o Magpie", Encerrar)]),
        Menu::new("Arquivo").items([
            MenuItem::action("Nova pasta", NovaPasta),
            MenuItem::action("Importar…", Importar),
            MenuItem::action("O que ficou de fora", VerDeFora),
            MenuItem::separator(),
            MenuItem::action("Fechar a janela", FecharJanela),
        ]),
        Menu::new("Editar").items([MenuItem::action("Colar", acoes::Colar)]),
        Menu::new("Item").items([
            MenuItem::action("Adicionar à pasta…", AdicionarAPasta),
            MenuItem::separator(),
            MenuItem::action("Mover para a lixeira", MoverParaLixeira),
        ]),
    ]);
}
