// Asteria is offline by default: the backend must never make outbound requests.
// Callers catch a rejected request and fall back to their bundled local responses.
function offlineError() {
    return Promise.reject(new Error("offline: external requests are disabled"));
}

module.exports = {
    downloadFromEpic: offlineError,
    getFromEpicCosmo: offlineError,
    getFromFortniteApi: offlineError,
};
