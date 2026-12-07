# Firma de código con SignPath Foundation

SignPath Foundation firma gratis los instaladores de proyectos de código abierto. El certificado sale a nombre de «SignPath Foundation», no al tuyo, y cada firma la apruebas tú.

Firmar no quita el aviso «Windows protegió tu PC» desde el primer día. SmartScreen confía en el certificado a medida que la gente instala sin problemas, y esa confianza se mantiene en todas las versiones firmadas con el mismo certificado.

## 1. Requisitos (ya cumplidos en el repo)

- Licencia aprobada por la OSI: [MIT](../LICENSE).
- Repositorio público, con el instalador compilado en GitHub Actions a partir de ese código.
- Política de firma y de privacidad publicadas en el [README](../README.md#firma-de-código).
- Sin componentes de código cerrado (Tauri y Angular son MIT o Apache).

Lo que te toca a ti:

- **Activar la verificación en dos pasos** en GitHub (*Settings → Password and authentication*). SignPath también la pide en su cuenta.
- Unir esta rama a `develop` y luego a `master`, para que la licencia y la política se vean en GitHub antes de postular.

## 2. Postular

Formulario: <https://signpath.org/apply>. Datos sugeridos:

| Campo | Valor |
|---|---|
| Project name | Listo |
| Repository | https://github.com/RickCBz/Listo |
| Homepage | https://rickcbz.github.io/Listo/ |
| License | MIT |
| Code signing policy | https://github.com/RickCBz/Listo#firma-de-código |
| Description | Free Windows tray app that accepts the match, bans and picks your champion in champion select when you are away from the PC. Uses only the local client API. |
| Build system | GitHub Actions (`.github/workflows/release.yml`) |

SignPath revisa cada proyecto a mano: puede tardar semanas y también puede rechazarlo.

## 3. Cuando aprueben

En SignPath, dentro de la organización que te creen:

1. En el proyecto (slug `Listo`), en *Trusted Build Systems*, conecta **GitHub.com**.
2. En *Artifact Configuration*, pega esto. GitHub entrega el instalador dentro de un zip:

   ```xml
   <?xml version="1.0" encoding="utf-8"?>
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <zip-file>
       <pe-file path="Listo_*_x64-setup.exe">
         <authenticode-sign/>
       </pe-file>
     </zip-file>
   </artifact-configuration>
   ```

3. Revisa que existan las políticas `test-signing` y `release-signing`, y que tú seas el *approver* de `release-signing`.
4. Crea un usuario de CI con rol *Submitter* y copia su **API token**.

En GitHub (*Settings → Secrets and variables → Actions*):

| Tipo | Nombre | Valor |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | El token del usuario de CI |
| Variable | `SIGNPATH_ORGANIZATION_ID` | El ID de tu organización en SignPath |
| Variable (opcional) | `SIGNPATH_SIGNING_POLICY` | `test-signing` para la primera prueba; si no lo pones, usa `release-signing` |

## 4. Cómo queda cada release

Al crear la etiqueta `vX.Y.Z`, [release.yml](../.github/workflows/release.yml) hace esto:

1. Compila el instalador.
2. Lo envía a SignPath y **espera hasta una hora a que apruebes la firma** en signpath.io.
3. Vuelve a firmar el archivo del actualizador (la firma de Tauri se calcula sobre el instalador final).
4. Publica el release con el instalador firmado, su `.sig` y `latest.json`.

Si borras la variable `SIGNPATH_ORGANIZATION_ID`, vuelve a publicar como antes, sin firma de Windows.
