function getFailure(response: Response): Promise<never> {
    return response
        .json()
        .then((failure) => Promise.reject(new Error(failure.message)), () => Promise.reject(new Error("Something went wrong.")));
}

function post(path: string, body: object): Promise<Response> {
    return fetch(path, {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(body)})
        .catch(() => Promise.reject(new Error("Something went wrong.")))
        .then((response) => (response.ok ? response : getFailure(response)));
}

export default post;
