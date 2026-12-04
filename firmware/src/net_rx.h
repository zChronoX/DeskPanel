#ifndef DP_NET_RX_H
#define DP_NET_RX_H

#include "protocol.h"
#include <stdbool.h>
#include <stdint.h>

bool dp_net_rx_start(uint16_t port);
void dp_net_rx_stop(void);

bool dp_net_rx_poll(dp_metrics_t *out, bool *connected_out, bool *just_connected_out);
bool dp_net_rx_poll_cfg_cmd(dp_board_cfg_cmd_t *out);

/**
 * Invia una riga JSON di comando dalla board all'agent connesso (terminata automaticamente da \n).
 */
bool dp_net_send_cmd(const char *json_cmd);

/**
 * Aggiorna il token LAN richiesto ai messaggi in arrivo. Va chiamata dal thread UI ogni volta
 * che il token cambia: il thread di rete legge solo questa copia, protetta dal lock.
 */
void dp_net_rx_set_token(const char *token);

/**
 * Restituisce l'indirizzo IP locale della board sulla connessione attiva (o "0.0.0.0") e l'interfaccia.
 */
void dp_net_rx_get_local_endpoint(char *ip_out, size_t ip_cap, char *iface_out, size_t iface_cap);

#endif /* DP_NET_RX_H */
