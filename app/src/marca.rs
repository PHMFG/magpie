use rookery::tokens::{Acento, Chassi, Cor, Marca, neutro};
use rookery::ui::Glifo;

const AZUL: Cor = Cor::hex(0x005DFF);
const AZUL_ESCURO: Cor = Cor::hex(0x004AD1);
const AZUL_CLARO: Cor = Cor::hex(0x7DA9FF);
const AZUL_SUAVE_NO_CLARO: Cor = Cor::hex(0xEBF1FF);
const AZUL_SUAVE_NO_ESCURO: Cor = Cor::hex(0x0B2354);
const CINZA_AZULADO: [Cor; 3] = [Cor::hex(0x252A33), Cor::hex(0x2F343E), Cor::hex(0x393F48)];

const ACENTO: Acento = Acento {
    fundo: AZUL,
    hover: AZUL_ESCURO,
    sobre: neutro::N0,
};

pub const MAGPIE: Marca = Marca {
    acento_no_claro: ACENTO,
    acento_no_escuro: ACENTO,
    texto_no_claro: AZUL,
    texto_no_escuro: AZUL_CLARO,
    suave_no_claro: AZUL_SUAVE_NO_CLARO,
    suave_no_escuro: AZUL_SUAVE_NO_ESCURO,
    chassi_claro: Chassi {
        fundo: AZUL,
        texto: neutro::N0,
        texto_medio: neutro::N0.com_opacidade(90),
        hover: neutro::N0.com_opacidade(14),
        contorno: AZUL,
        ativo: neutro::N0,
        ativo_contagem: neutro::N500,
    },
    chassi_escuro: Chassi {
        fundo: CINZA_AZULADO[0],
        texto: neutro::N0,
        texto_medio: neutro::N300,
        hover: CINZA_AZULADO[1],
        contorno: CINZA_AZULADO[0],
        ativo: CINZA_AZULADO[2],
        ativo_contagem: neutro::N300,
    },
};

pub const LADO_DO_GLIFO: u8 = 5;
pub const DESENHO_DA_MOLDURA: [u8; LADO_DO_GLIFO as usize] =
    [0b11111, 0b10001, 0b10101, 0b10001, 0b11111];
pub const MOLDURA: Glifo = Glifo::novo(DESENHO_DA_MOLDURA);

#[cfg(test)]
mod testes {
    use rookery::tokens::{Modo, Tema};

    use super::MAGPIE;

    const MINIMO_PARA_TEXTO: f64 = 4.5;

    #[test]
    fn o_texto_se_le_no_claro_e_no_escuro() {
        for modo in [Modo::Claro, Modo::Escuro] {
            let tema = Tema::novo(&MAGPIE, modo);
            let pares = [
                (tema.sobre_acento, tema.acento),
                (tema.texto_acento, tema.fundo.painel),
                (tema.texto_acento, tema.suave),
                (tema.chassi.texto, tema.chassi.fundo),
                (tema.chassi.ativo_contagem, tema.chassi.ativo),
            ];
            for (texto, fundo) in pares {
                assert!(texto.contraste(fundo) >= MINIMO_PARA_TEXTO, "{modo:?}");
            }
        }
    }
}
