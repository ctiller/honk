/* The few UEFI types the boot shim uses (UEFI 2.10, chapters 4, 7, 12, 13). */
#ifndef HV_EFI_H
#define HV_EFI_H

typedef unsigned long long u64;
typedef unsigned int u32;
typedef unsigned short u16;
typedef unsigned char u8;
typedef u64 efi_status;
typedef void *efi_handle;
typedef u16 char16;

#define EFIAPI __attribute__((ms_abi))
#define EFI_SUCCESS 0
#define EFI_BUFFER_TOO_SMALL (0x8000000000000000ULL | 5)

typedef struct {
    u32 a;
    u16 b, c;
    u8 d[8];
} efi_guid;

typedef struct {
    u64 signature;
    u32 revision, header_size, crc32, reserved;
} efi_table_header;

typedef struct efi_simple_text_output {
    void *reset;
    efi_status(EFIAPI *output_string)(struct efi_simple_text_output *, char16 *);
} efi_simple_text_output;

typedef struct {
    u32 type, pad;
    u64 physical_start, virtual_start, pages, attribute;
} efi_memory_descriptor;

typedef struct {
    efi_table_header hdr;
    void *raise_tpl, *restore_tpl;
    efi_status(EFIAPI *allocate_pages)(u32 type, u32 mem_type, u64 pages, u64 *addr);
    efi_status(EFIAPI *free_pages)(u64 addr, u64 pages);
    efi_status(EFIAPI *get_memory_map)(u64 *size, efi_memory_descriptor *map, u64 *key,
                                       u64 *desc_size, u32 *desc_version);
    efi_status(EFIAPI *allocate_pool)(u32 mem_type, u64 size, void **out);
    efi_status(EFIAPI *free_pool)(void *p);
    void *create_event, *set_timer, *wait_for_event, *signal_event, *close_event,
        *check_event;
    void *install_protocol_interface, *reinstall_protocol_interface,
        *uninstall_protocol_interface;
    efi_status(EFIAPI *handle_protocol)(efi_handle, efi_guid *, void **);
    void *reserved, *register_protocol_notify, *locate_handle, *locate_device_path,
        *install_configuration_table;
    void *load_image, *start_image, *exit, *unload_image;
    efi_status(EFIAPI *exit_boot_services)(efi_handle, u64 map_key);
} efi_boot_services;

typedef struct {
    efi_table_header hdr;
    char16 *vendor;
    u32 revision;
    efi_handle con_in_handle;
    void *con_in;
    efi_handle con_out_handle;
    efi_simple_text_output *con_out;
    efi_handle std_err_handle;
    void *std_err;
    void *runtime_services;
    efi_boot_services *boot_services;
} efi_system_table;

typedef struct {
    u32 revision;
    efi_handle parent;
    efi_system_table *system_table;
    efi_handle device;
    void *file_path, *reserved;
    u32 load_options_size;
    void *load_options;
    void *image_base;
    u64 image_size;
} efi_loaded_image;

typedef struct efi_file {
    u64 revision;
    efi_status(EFIAPI *open)(struct efi_file *, struct efi_file **, char16 *, u64 mode, u64 attr);
    efi_status(EFIAPI *close)(struct efi_file *);
    void *del;
    efi_status(EFIAPI *read)(struct efi_file *, u64 *size, void *buf);
    void *write, *get_position, *set_position;
    efi_status(EFIAPI *get_info)(struct efi_file *, efi_guid *, u64 *size, void *buf);
} efi_file;

typedef struct efi_simple_fs {
    u64 revision;
    efi_status(EFIAPI *open_volume)(struct efi_simple_fs *, efi_file **);
} efi_simple_fs;

typedef struct {
    u64 size, file_size, physical_size;
    u8 times[48];
    u64 attribute;
} efi_file_info;

#define EFI_LOADED_IMAGE_GUID {0x5b1b31a1, 0x9562, 0x11d2, {0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}
#define EFI_SIMPLE_FS_GUID {0x964e5b22, 0x6459, 0x11d2, {0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}
#define EFI_FILE_INFO_GUID {0x09576e92, 0x6d3f, 0x11d2, {0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b}}

#endif
