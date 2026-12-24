#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use apoio::{Acervo, Prova};
use gpui::{
    ClipboardItem, ExternalPaths, FileDropEvent, Pixels, PlatformInput, Point, TestAppContext,
    point, px,
};
use rookery::store::{Consulta, Regra};

const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));
const INSPETOR: Point<Pixels> = point(px(1300.0), px(400.0));
const LISTA: &str = "Copiar a lista do que ficou de fora?";
const MAIS_QUE_UM_AVISO: Duration = Duration::from_secs(60);
const PRIMEIRA_PASTA_DA_BARRA: Point<Pixels> = point(px(60.0), px(298.0));

fn textos(acervo: &Acervo, quantos: usize) -> Vec<PathBuf> {
    (0..quantos)
        .map(|numero| {
            let caminho = acervo.pasta().join(format!("{numero}.txt"));
            std::fs::write(&caminho, numero.to_string()).expect("a pasta aceita escrita");
            caminho
        })
        .collect()
}

fn apagar(arquivos: &[PathBuf]) {
    for arquivo in arquivos {
        std::fs::remove_file(arquivo).expect("o arquivo existe");
    }
}

fn esperar_na_lista(prova: &mut Prova, nomes: &[&str]) {
    for nome in nomes {
        prova.esperar(nome, |prova| prova.textos().contains(&(*nome).to_owned()));
    }
}

fn soltar_durante_a_importacao(prova: &mut Prova, arquivos: &[PathBuf]) {
    let position = MEIO_DO_PAINEL;
    let paths = ExternalPaths(arquivos.iter().cloned().collect());
    for evento in [
        FileDropEvent::Entered { position, paths },
        FileDropEvent::Submit { position },
    ] {
        prova.cx.update(|janela, cx| {
            janela.dispatch_event(PlatformInput::FileDrop(evento), cx);
        });
    }
}

fn ver_pelo_menu_arquivo(prova: &mut Prova) {
    prova.cx.update(|janela, cx| {
        let ver = cx
            .build_action("magpie::VerDeFora", None)
            .expect("a ação existe");
        janela.dispatch_action(ver, cx);
    });
    prova.cx.run_until_parked();
}

fn a_linha_do_menu_vale(prova: &mut Prova) -> bool {
    prova.cx.run_until_parked();
    prova.cx.update(|janela, cx| {
        let ver = cx
            .build_action("magpie::VerDeFora", None)
            .expect("a ação existe");
        janela.is_action_available(ver.as_ref(), cx)
    })
}

fn copiado(prova: &Prova) -> String {
    prova
        .cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("há um texto copiado")
}

fn quantos(acervo: &Acervo, consulta: &Consulta) -> usize {
    acervo
        .biblioteca()
        .leitor()
        .and_then(|leitor| leitor.contar(consulta))
        .expect("a biblioteca responde")
}

#[gpui::test]
fn soltar_no_painel_guarda_o_arquivo(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.passar_com_arquivos(MEIO_DO_PAINEL, std::slice::from_ref(&corvo));
    prova.esperar_texto("Group", "Soltar arquivos");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
    prova.esperar_texto("Status", "1 arquivo guardado.");
    assert!(!prova.nomes("Group").contains(&"Soltar arquivos".to_owned()));
}

#[gpui::test]
fn soltar_depois_de_usar_o_teclado_tambem_guarda(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.teclar("tab");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn soltar_fora_do_painel_tambem_guarda_uma_vez_so(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(INSPETOR, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn soltar_na_pasta_da_barra_guarda_dentro_dela(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    acervo
        .biblioteca()
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(PRIMEIRA_PASTA_DA_BARRA, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
    prova.acionar("Pretas");
    prova.esperar_itens(&["corvo"]);
}

#[gpui::test]
fn importar_com_uma_pasta_aberta_guarda_nela(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    acervo
        .biblioteca()
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Pretas");
    prova.esperar_texto("Button", "Escolher arquivos");
    prova.acionar("Importar");
    prova.responder_escolha(Some(vec![corvo]));
    prova.esperar_itens(&["corvo"]);
}

#[gpui::test]
fn o_atalho_abre_a_escolha_de_arquivos(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.teclar("cmd-shift-i");
    assert!(prova.cx.did_prompt_for_paths());
}

#[gpui::test]
fn quinhentos_arquivos_entram_todos(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 500);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar_texto("Status", "500 arquivos guardados.");
    assert_eq!(quantos(&acervo, &Consulta::default()), 501);
}

#[gpui::test]
fn cancelar_no_meio_mantem_o_que_ja_entrou(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 40);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 8 de 40");
    prova.ir_ate_sem_andar("Cancelar");
    prova.andar_ate("Status", "Guardando 16 de 40");
    prova.teclar_sem_andar("enter");
    prova.esperar_texto("Status", "Cancelado. 24 arquivos guardados, 16 de fora.");
    assert_eq!(quantos(&acervo, &Consulta::default()), 25);
}

#[gpui::test]
fn o_que_chega_durante_uma_importacao_espera_a_vez(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 24);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos[..20]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos[20..]);
    prova.esperar_texto("Status", "20 arquivos guardados.");
    prova.esperar_texto("Status", "4 arquivos guardados.");
    let sem_pasta = Consulta::default().com(Regra::SemPasta);
    assert_eq!(quantos(&acervo, &sem_pasta), 25);
}

#[gpui::test]
fn o_arquivo_que_sumiu_aparece_no_aviso(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut arquivos = textos(&acervo, 2);
    std::fs::remove_file(&arquivos[0]).expect("o arquivo existe");
    arquivos.push(acervo.foto("corvo"));
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar("o aviso da falha", |prova| {
        prova
            .nomes("Alert")
            .iter()
            .any(|frase| frase.starts_with("2 arquivos guardados. 0.txt ficou de fora: "))
    });
    prova.esperar_itens(&["1", "corvo", "pega"]);
}

#[gpui::test]
fn cada_arquivo_que_ficou_de_fora_continua_na_tela_depois_do_aviso(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 5);
    apagar(&arquivos[..3]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar_itens(&["3", "4", "pega"]);
    esperar_na_lista(&mut prova, &["0.txt", "1.txt", "2.txt"]);
    prova.cx.executor().advance_clock(MAIS_QUE_UM_AVISO);
    prova.esperar("o aviso sair", |prova| prova.nomes("Alert").is_empty());
    esperar_na_lista(&mut prova, &["0.txt", "1.txt", "2.txt"]);
}

#[gpui::test]
fn a_foto_sem_permissao_dentro_da_pasta_diz_o_motivo(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let viagem = acervo.pasta().join("Viagem");
    std::fs::create_dir(&viagem).expect("a pasta aceita escrita");
    for nome in ["corvo", "gralha"] {
        std::fs::rename(acervo.foto(nome), viagem.join(format!("{nome}.png")))
            .expect("a foto muda de pasta");
    }
    std::fs::set_permissions(viagem.join("corvo.png"), Permissions::from_mode(0o000))
        .expect("a foto é deste usuário");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &[viagem]);
    prova.esperar_itens(&["gralha", "pega"]);
    esperar_na_lista(
        &mut prova,
        &["corvo.png", "Viagem", "Sem permissão para ler."],
    );
}

#[gpui::test]
fn cancelar_tambem_mostra_o_que_falhou_antes(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 40);
    apagar(&arquivos[..2]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 10 de 40");
    prova.ir_ate_sem_andar("Cancelar");
    prova.andar_ate("Status", "Guardando 18 de 40");
    prova.teclar_sem_andar("enter");
    prova.esperar_texto("Status", "Cancelado. 24 arquivos guardados, 16 de fora.");
    esperar_na_lista(&mut prova, &["0.txt", "1.txt"]);
}

#[gpui::test]
fn depois_de_cancelar_da_para_ver_o_que_nao_teve_vez(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 24);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 8 de 24");
    prova.ir_ate_sem_andar("Cancelar");
    prova.teclar_sem_andar("enter");
    prova.esperar_texto("Status", "Cancelado. 16 arquivos guardados, 8 de fora.");
    assert!(prova.nomes("Dialog").is_empty());
    prova.cx.executor().advance_clock(MAIS_QUE_UM_AVISO);
    prova.esperar("o aviso sair", |prova| prova.nomes("Status").is_empty());
    ver_pelo_menu_arquivo(&mut prova);
    esperar_na_lista(
        &mut prova,
        &["16.txt", "Não entrou: a importação foi cancelada."],
    );
}

#[gpui::test]
fn copiar_a_lista_leva_o_caminho_e_o_motivo_de_cada_um(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 40);
    apagar(&arquivos);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar_texto("Dialog", LISTA);
    prova.acionar_no_dialogo("Copiar a lista");
    prova.esperar_texto("Status", "Lista copiada.");
    assert!(prova.nomes("Dialog").is_empty());
    let esperada: Vec<String> = arquivos
        .iter()
        .map(|arquivo| format!("{}\tNão está mais nesse lugar.", arquivo.display()))
        .collect();
    assert_eq!(copiado(&prova), esperada.join("\n"));
}

#[gpui::test]
fn enter_quando_a_lista_abre_nao_troca_o_que_a_pessoa_copiou(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 3);
    apagar(&arquivos);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova
        .cx
        .write_to_clipboard(ClipboardItem::new_string("um recado".to_owned()));
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar_texto("Dialog", LISTA);
    prova.teclar("enter");
    prova.teclar("space");
    assert_eq!(prova.nomes("Dialog"), [LISTA]);
    assert_eq!(copiado(&prova), "um recado");
}

#[gpui::test]
fn a_lista_fechada_sem_querer_volta_pelo_menu_arquivo(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 3);
    apagar(&arquivos);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    assert!(!a_linha_do_menu_vale(&mut prova));
    ver_pelo_menu_arquivo(&mut prova);
    assert!(prova.nomes("Dialog").is_empty());
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    prova.esperar_texto("Dialog", LISTA);
    prova.teclar("escape");
    prova.esperar_texto("Status", "A lista continua no menu Arquivo.");
    prova.acionar("Ver quais");
    prova.esperar_texto("Dialog", LISTA);
    prova.teclar("escape");
    prova.cx.executor().advance_clock(MAIS_QUE_UM_AVISO);
    prova.esperar("o aviso sair", |prova| prova.nomes("Status").is_empty());
    assert!(a_linha_do_menu_vale(&mut prova));
    ver_pelo_menu_arquivo(&mut prova);
    esperar_na_lista(&mut prova, &["0.txt", "1.txt", "2.txt"]);
    assert!(!a_linha_do_menu_vale(&mut prova));
}

#[gpui::test]
fn a_lista_rola_pelo_teclado(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 40);
    apagar(&arquivos);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    esperar_na_lista(&mut prova, &["0.txt", "5.txt"]);
    prova.teclar("end");
    esperar_na_lista(&mut prova, &["34.txt", "39.txt"]);
    prova.teclar("up");
    esperar_na_lista(&mut prova, &["33.txt"]);
    prova.teclar("home");
    esperar_na_lista(&mut prova, &["0.txt"]);
}

#[gpui::test]
fn o_motivo_da_parada_fica_na_lista_e_no_que_foi_copiado(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 24);
    let pretas = acervo
        .biblioteca()
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Pretas");
    prova.esperar_texto("Button", "Escolher arquivos");
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 8 de 24");
    acervo
        .biblioteca()
        .apagar_pasta(pretas)
        .expect("a pasta existe");
    prova.esperar_texto("Dialog", LISTA);
    let motivo = "Não entrou: a pasta não existe na biblioteca.";
    esperar_na_lista(&mut prova, &["16.txt", motivo]);
    let frase = prova.descricoes("Dialog").remove(0);
    assert!(frase.contains("ficaram de fora: a pasta não existe na biblioteca; atualize"));
    prova.cx.executor().advance_clock(MAIS_QUE_UM_AVISO);
    prova.acionar_no_dialogo("Copiar a lista");
    let copiado = copiado(&prova);
    assert_eq!(copiado.lines().count(), 8);
    assert!(copiado.lines().all(|linha| linha.ends_with(motivo)));
}

#[gpui::test]
fn se_a_biblioteca_nao_abre_a_lista_traz_o_que_foi_solto(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 2);
    let biblioteca = acervo.biblioteca().pasta().to_owned();
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    std::fs::rename(&biblioteca, acervo.pasta().join("outro lugar")).expect("a pasta muda");
    prova.soltar(MEIO_DO_PAINEL, &arquivos);
    esperar_na_lista(&mut prova, &["0.txt", "1.txt"]);
    prova.esperar("o motivo", |prova| {
        prova
            .textos()
            .iter()
            .any(|texto| texto.starts_with("Não entrou: não há biblioteca em "))
    });
}

#[gpui::test]
fn a_segunda_lista_espera_a_pessoa_fechar_a_primeira(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut arquivos = textos(&acervo, 25);
    let segunda = arquivos.split_off(24);
    apagar(&arquivos[..1]);
    apagar(&segunda);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 9 de 24");
    soltar_durante_a_importacao(&mut prova, &segunda);
    esperar_na_lista(&mut prova, &["0.txt"]);
    prova.cx.executor().advance_clock(MAIS_QUE_UM_AVISO);
    assert!(!prova.textos().contains(&"24.txt".to_owned()));
    prova.teclar("escape");
    esperar_na_lista(&mut prova, &["24.txt"]);
    assert!(!prova.textos().contains(&"0.txt".to_owned()));
}

#[gpui::test]
fn a_biblioteca_que_some_no_meio_mostra_o_que_nao_entrou(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let arquivos = textos(&acervo, 16);
    let biblioteca = acervo.biblioteca().pasta().to_owned();
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 8 de 16");
    std::fs::rename(&biblioteca, acervo.pasta().join("outro lugar")).expect("a pasta muda");
    prova.esperar("o aviso da parada", |prova| {
        !prova.nomes("Alert").is_empty()
    });
    esperar_na_lista(&mut prova, &["8.txt", "9.txt"]);
}

#[gpui::test]
fn soltar_uma_pasta_na_primeira_tela_cria_a_biblioteca_com_ela(cx: &mut TestAppContext) {
    let acervo = Acervo::vazio();
    let aves = acervo.pasta().join("Aves");
    std::fs::create_dir(&aves).expect("a pasta aceita escrita");
    std::fs::rename(acervo.foto("pega"), aves.join("pega.png")).expect("a foto muda de pasta");
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Escolher arquivos");
    prova.soltar(MEIO_DO_PAINEL, &[aves]);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Aves");
    prova.esperar_itens(&["pega"]);
}
