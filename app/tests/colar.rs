#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use std::io::Cursor;

use apoio::{Acervo, Prova};
use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat, TestAppContext};
use image::{Rgb, RgbImage};

fn copiar_imagem(prova: &Prova) {
    let mut bytes = Cursor::new(Vec::new());
    RgbImage::from_pixel(64, 48, Rgb([0, 93, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a imagem vira PNG");
    let imagem = Image::from_bytes(ImageFormat::Png, bytes.into_inner());
    prova
        .cx
        .write_to_clipboard(ClipboardItem::new_image(&imagem));
}

fn esperar_coladas(prova: &mut Prova, quantas: usize) {
    prova.esperar("a imagem colada", |prova| {
        let itens = prova.itens();
        itens.len() == quantas && itens.iter().any(|nome| nome.starts_with("Imagem colada "))
    });
}

#[gpui::test]
fn colar_uma_imagem_cria_um_item_com_ela(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    copiar_imagem(&prova);
    prova.teclar("cmd-v");
    esperar_coladas(&mut prova, 2);
    prova.esperar_texto("Status", "Imagem guardada.");
}

#[gpui::test]
fn colar_com_uma_pasta_aberta_guarda_nela(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    acervo
        .biblioteca()
        .criar_pasta("Azuis", None)
        .expect("a pasta é criada");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Azuis");
    prova.esperar_texto("Button", "Escolher arquivos");
    copiar_imagem(&prova);
    prova.teclar("cmd-v");
    esperar_coladas(&mut prova, 1);
}

#[gpui::test]
fn colar_arquivos_copiados_no_finder_tambem_guarda(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(ExternalPaths(
            [corvo].into_iter().collect(),
        ))],
    });
    prova.teclar("cmd-v");
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn colar_texto_diz_que_nao_ha_imagem(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova
        .cx
        .write_to_clipboard(ClipboardItem::new_string("pega".to_owned()));
    prova.teclar("cmd-v");
    prova.esperar_texto("Status", "Não há imagem nem arquivo para colar.");
    assert_eq!(prova.itens(), ["pega"]);
}

#[gpui::test]
fn colar_na_primeira_tela_cria_a_biblioteca_com_a_imagem(cx: &mut TestAppContext) {
    let acervo = Acervo::vazio();
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Escolher arquivos");
    copiar_imagem(&prova);
    prova.teclar("cmd-v");
    esperar_coladas(&mut prova, 1);
}

#[gpui::test]
fn colar_com_a_lixeira_aberta_leva_para_a_entrada(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo
        .biblioteca()
        .mandar_para_lixeira(&itens[..1])
        .expect("o item vai para a lixeira");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Lixeira");
    prova.esperar_itens(&["gralha"]);
    copiar_imagem(&prova);
    prova.teclar("cmd-v");
    esperar_coladas(&mut prova, 2);
}
