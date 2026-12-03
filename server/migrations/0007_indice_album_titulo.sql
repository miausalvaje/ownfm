-- Buscar álbumes por título (para unir los de colaboraciones con el del artista principal).
CREATE INDEX albums_title_key ON albums(title_key);
