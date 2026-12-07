#ifndef DP_NET_RX_H
#define DP_NET_RX_H

#include "pc_select.h"
#include "protocol.h"
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct {
    int  connected_count;                /* 0, 1, o 2 */
    int  active_slot;                    /* -1, 0, o 1 */
    bool manual_override;                /* true se scelto manualmente */
    bool active_changed;                 /* true quando il PC attivo e' cambiato */
    char active_host[48];
    char other_host[48];
    bool other_connected;
    bool other_gaming;
    bool slot_connected[DP_MAX_AGENTS];
    bool slot_just_connected[DP_MAX_AGENTS];
    bool slot_gaming[DP_MAX_AGENTS];
    char slot_hosts[DP_MAX_AGENTS][48];
} dp_net_multi_state_t;

bool dp_net_rx_start(uint16_t port);
void dp_net_rx_stop(void);

bool dp_net_rx_poll(dp_metrics_t *out, bool *connected_out, bool *just_connected_out);
void dp_net_rx_poll_multi(dp_net_multi_state_t *out);
bool dp_net_rx_poll_cfg_cmd(dp_board_cfg_cmd_t *out);

/**
 * Invia una riga JSON di comando dalla board al solo PC attivo (terminata da \n).
 */
bool dp_net_send_cmd(const char *json_cmd);

/**
 * Invia una riga JSON di comando a uno specifico slot connesso (0 o 1).
 */
bool dp_net_send_cmd_slot(int slot_idx, const char *json_cmd);

/**
 * Invia una riga JSON di comando a tutti gli agent connessi (es. risposte OTA/setup).
 */
bool dp_net_send_cmd_all(const char *json_cmd);

/**
 * Aggiorna il token LAN richiesto ai messaggi in arrivo.
 */
void dp_net_rx_set_token(const char *token);

/**
 * Aggiorna il nome host del PC principale (criterio 4 in modalita' due PC).
 */
void dp_net_rx_set_primary_pc(const char *host);

/**
 * Passa manualmente all'altro PC collegato (valido finche' resta connesso).
 */
bool dp_net_rx_switch_active_pc(void);

/**
 * Restituisce l'indirizzo IP locale della board sulla connessione attiva (o "0.0.0.0") e l'interfaccia.
 */
void dp_net_rx_get_local_endpoint(char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap);

/**
 * Restituisce IP locale e interfaccia per uno specifico slot (0 o 1).
 */
void dp_net_rx_get_slot_endpoint(int slot_idx, char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap);

#endif /* DP_NET_RX_H */
