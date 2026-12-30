/* HotRC CT-8B full reclaimed UI Flash (17.2 KB contiguous + caves) & safe RAM */
MEMORY
{
    FLASH      (rx)  : ORIGIN = 0x08012058, LENGTH = 0x3628  /* 13,864 B: strictly 0x08012058..0x08015680 (identical to v116!) */
    FLASH_MENU (rx)  : ORIGIN = 0x0801168C, LENGTH = 0x07B4  /*  1,972 B: strictly BEFORE 0x08011E40 (stock b #0x8011ea8)! */
    FLASH_B1   (r)   : ORIGIN = 0x0800BB18, LENGTH = 0x01E8  /*    488 B: ASCII8 */
    FLASH_ICON (r)   : ORIGIN = 0x0801686C, LENGTH = 0x014C  /*    332 B: ICONS12 + MENU_TILES */
    FLASH_FF2  (rx)  : ORIGIN = 0x08016B30, LENGTH = 0x0134  /*    308 B: rbox + core strings */
    FLASH_FF3  (rx)  : ORIGIN = 0x08016DEC, LENGTH = 0x0130  /*    304 B: draw_f8_str */
    RAM        (rwx) : ORIGIN = 0x20001EA0, LENGTH = 0x00A0  /*    160 B: UI + CFG (cal_mid at 0x20001F80) */
}

ENTRY(ui_full)

SECTIONS
{
    .text : ALIGN(4)
    {
        KEEP(*(.text.ui_full))
        KEEP(*(.text.ui_tick))
        *(.text .text.*)
        . = ALIGN(4);
    } > FLASH

    .rodata : ALIGN(4)
    {
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } > FLASH

    .pages_code : ALIGN(4)
    {
        *(.pages_code .pages_code.*)
        . = ALIGN(4);
    } > FLASH

    .menu_extra : ALIGN(4)
    {
        *(.menu_extra .menu_extra.*)
        . = ALIGN(4);
    } > FLASH_MENU

    .rodata_b1 : ALIGN(4)
    {
        KEEP(*(.rodata_b1))
        . = ALIGN(4);
    } > FLASH_B1

    .rodata_icon : ALIGN(4)
    {
        KEEP(*(.rodata_icon))
        . = ALIGN(4);
    } > FLASH_ICON

    .rodata_ff2 : ALIGN(4)
    {
        *(.rbox_code)
        KEEP(*(.rodata_ff2))
        . = ALIGN(4);
    } > FLASH_FF2

    .code_ff3 : ALIGN(4)
    {
        *(.icon_code)
        . = ALIGN(4);
    } > FLASH_FF3

    .bss (NOLOAD) : ALIGN(4)
    {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4);
        __bss_end = .;
    } > RAM

    /DISCARD/ :
    {
        *(.ARM.exidx*)
        *(.ARM.extab*)
        *(.comment*)
        *(.debug*)
    }
}
